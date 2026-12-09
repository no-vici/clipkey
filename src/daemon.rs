use crate::ipc::{ClipItemSummary, IpcRequest, IpcResponse, SOCKET_PATH};
use crate::platform::{self, ClipboardData};
use crate::storage::{ContentType, Storage};
use anyhow::{Context, Result};
use regex::Regex;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(250);

pub fn run_daemon(db_path: &Path, max_items: usize, ignore_patterns: Vec<String>) -> Result<()> {
    let ignore_regexes: Vec<Regex> = ignore_patterns
        .iter()
        .map(|p| Regex::new(p).with_context(|| format!("Invalid ignore regex: {}", p)))
        .collect::<Result<Vec<_>>>()?;

    let storage = Arc::new(Mutex::new(
        Storage::open(db_path).context("Failed to open SQLite storage")?,
    ));

    // Remove stale socket if it exists
    if Path::new(SOCKET_PATH).exists() {
        let _ = std::fs::remove_file(SOCKET_PATH);
    }

    let listener = UnixListener::bind(SOCKET_PATH)
        .with_context(|| format!("Failed to bind Unix socket at {}", SOCKET_PATH))?;

    // Clipboard watcher thread
    let watcher_storage = Arc::clone(&storage);
    thread::spawn(move || {
        let mut last_data: Option<ClipboardData> = None;
        loop {
            if let Ok(Some(data)) = platform::read_clipboard() {
                if last_data.as_ref() != Some(&data) {
                    let ignored = match &data {
                        ClipboardData::Text(t) => ignore_regexes.iter().any(|re| re.is_match(t)),
                        _ => false,
                    };
                    if ignored {
                        last_data = Some(data);
                        thread::sleep(POLL_INTERVAL);
                        continue;
                    }
                    if let Ok(guard) = watcher_storage.lock() {
                        let res = match &data {
                            ClipboardData::Text(t) => guard.insert_item(
                                ContentType::Text,
                                Some(t.as_str()),
                                None,
                                max_items,
                            ),
                            ClipboardData::ImagePng(b) => guard.insert_item(
                                ContentType::ImagePng,
                                None,
                                Some(b.as_slice()),
                                max_items,
                            ),
                            ClipboardData::ImageJpeg(b) => guard.insert_item(
                                ContentType::ImageJpeg,
                                None,
                                Some(b.as_slice()),
                                max_items,
                            ),
                        };
                        if res.is_ok() {
                            last_data = Some(data);
                        }
                    }
                }
            }
            thread::sleep(POLL_INTERVAL);
        }
    });

    // IPC server loop
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let ipc_storage = Arc::clone(&storage);
                thread::spawn(move || {
                    let _ = handle_client(stream, &ipc_storage);
                });
            }
            Err(_) => continue,
        }
    }

    Ok(())
}

fn handle_client(mut stream: UnixStream, storage: &Arc<Mutex<Storage>>) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(());
    }

    let req: IpcRequest = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(e) => {
            let resp = IpcResponse::Error(format!("Invalid request: {}", e));
            let payload = serde_json::to_string(&resp)?;
            stream.write_all(payload.as_bytes())?;
            stream.write_all(b"\n")?;
            return Ok(());
        }
    };

    let resp = process_request(req, storage);
    let payload = serde_json::to_string(&resp)?;
    stream.write_all(payload.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    Ok(())
}

fn process_request(req: IpcRequest, storage: &Arc<Mutex<Storage>>) -> IpcResponse {
    let guard = match storage.lock() {
        Ok(g) => g,
        Err(e) => return IpcResponse::Error(format!("Storage lock error: {}", e)),
    };

    match req {
        IpcRequest::List { limit } => match guard.list_items(limit) {
            Ok(items) => {
                let summaries = items.iter().map(ClipItemSummary::from).collect();
                IpcResponse::Items(summaries)
            }
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::TogglePin { id } => match guard.toggle_pin(id) {
            Ok(pinned) => IpcResponse::Pinned(pinned),
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::Delete { id } => match guard.delete_item(id) {
            Ok(()) => IpcResponse::Ok,
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::ClearUnpinned => match guard.clear_unpinned() {
            Ok(()) => IpcResponse::Ok,
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::UpdateText { id, text } => match guard.update_text(id, &text) {
            Ok(()) => IpcResponse::Ok,
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::GetBlob { id } => match guard.get_item(id) {
            Ok(Some(item)) => IpcResponse::Blob(item.blob_data.unwrap_or_default()),
            Ok(None) => IpcResponse::Error("Item not found".to_string()),
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::Select { id } => match guard.get_item(id) {
            Ok(Some(item)) => {
                let data = match item.content_type {
                    ContentType::Text => {
                        ClipboardData::Text(item.text_content.unwrap_or_default())
                    }
                    ContentType::ImagePng => {
                        ClipboardData::ImagePng(item.blob_data.unwrap_or_default())
                    }
                    ContentType::ImageJpeg => {
                        ClipboardData::ImageJpeg(item.blob_data.unwrap_or_default())
                    }
                };
                match platform::write_clipboard(&data) {
                    Ok(()) => IpcResponse::Ok,
                    Err(e) => IpcResponse::Error(e.to_string()),
                }
            }
            Ok(None) => IpcResponse::Error("Item not found".to_string()),
            Err(e) => IpcResponse::Error(e.to_string()),
        },
    }
}
