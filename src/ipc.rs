use crate::storage::{ClipItem, ContentType};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

pub const SOCKET_PATH: &str = "/tmp/clipkey.sock";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipItemSummary {
    pub id: i64,
    pub content_type: ContentType,
    pub text_content: Option<String>,
    pub blob_len: usize,
    pub is_pinned: bool,
    pub created_at: i64,
}

impl From<&ClipItem> for ClipItemSummary {
    fn from(item: &ClipItem) -> Self {
        Self {
            id: item.id,
            content_type: item.content_type,
            text_content: item.text_content.clone(),
            blob_len: item.blob_data.as_ref().map(|b| b.len()).unwrap_or(0),
            is_pinned: item.is_pinned,
            created_at: item.created_at,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum IpcRequest {
    List { limit: usize },
    TogglePin { id: i64 },
    Delete { id: i64 },
    ClearUnpinned,
    UpdateText { id: i64, text: String },
    GetBlob { id: i64 },
    Select { id: i64 },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum IpcResponse {
    Items(Vec<ClipItemSummary>),
    Pinned(bool),
    Blob(Vec<u8>),
    Ok,
    Error(String),
}

pub fn send_request(req: &IpcRequest) -> Result<IpcResponse> {
    let mut stream = UnixStream::connect(SOCKET_PATH)
        .with_context(|| format!("Failed to connect to clipkey daemon at {}", SOCKET_PATH))?;

    let payload = serde_json::to_string(req)?;
    stream.write_all(payload.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;

    let resp: IpcResponse = serde_json::from_str(line.trim())?;
    Ok(resp)
}
