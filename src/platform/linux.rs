use super::ClipboardData;
use anyhow::Result;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use wl_clipboard_rs::copy::{MimeType as CopyMimeType, Options, Source};
use wl_clipboard_rs::paste::{get_contents, get_mime_types, ClipboardType, MimeType, Seat};

const PASSWORD_MANAGER_HINT: &str = "x-kde-passwordManagerHint";

pub fn read_clipboard() -> Result<Option<ClipboardData>> {
    let mime_types = match get_mime_types(ClipboardType::Regular, Seat::Unspecified) {
        Ok(types) => types,
        Err(_) => return Ok(None),
    };

    // Security & Privacy: skip if password manager hint is present
    if mime_types.contains(PASSWORD_MANAGER_HINT) {
        return Ok(None);
    }

    // Prefer PNG, then JPEG, then Text
    if mime_types.contains("image/png") {
        if let Ok((mut pipe, _)) = get_contents(
            ClipboardType::Regular,
            Seat::Unspecified,
            MimeType::Specific("image/png"),
        ) {
            let mut buf = Vec::new();
            if pipe.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                return Ok(Some(ClipboardData::ImagePng(buf)));
            }
        }
    }

    if mime_types.contains("image/jpeg") {
        if let Ok((mut pipe, _)) = get_contents(
            ClipboardType::Regular,
            Seat::Unspecified,
            MimeType::Specific("image/jpeg"),
        ) {
            let mut buf = Vec::new();
            if pipe.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                return Ok(Some(ClipboardData::ImageJpeg(buf)));
            }
        }
    }

    if let Ok((mut pipe, _)) = get_contents(
        ClipboardType::Regular,
        Seat::Unspecified,
        MimeType::Text,
    ) {
        let mut text = String::new();
        if pipe.read_to_string(&mut text).is_ok() && !text.is_empty() {
            return Ok(Some(ClipboardData::Text(text)));
        }
    }

    Ok(None)
}

pub fn write_clipboard(data: &ClipboardData) -> Result<()> {
    let opts = Options::new();
    let res = match data {
        ClipboardData::Text(text) => opts.copy(
            Source::Bytes(text.as_bytes().to_vec().into_boxed_slice()),
            CopyMimeType::Text,
        ),
        ClipboardData::ImagePng(bytes) => opts.copy(
            Source::Bytes(bytes.clone().into_boxed_slice()),
            CopyMimeType::Specific("image/png".to_string()),
        ),
        ClipboardData::ImageJpeg(bytes) => opts.copy(
            Source::Bytes(bytes.clone().into_boxed_slice()),
            CopyMimeType::Specific("image/jpeg".to_string()),
        ),
    };

    if res.is_ok() {
        return Ok(());
    }

    // Fallback to wl-copy CLI (forks in background to keep ownership)
    let (mime, bytes): (&str, &[u8]) = match data {
        ClipboardData::Text(t) => ("text/plain;charset=utf-8", t.as_bytes()),
        ClipboardData::ImagePng(b) => ("image/png", b.as_slice()),
        ClipboardData::ImageJpeg(b) => ("image/jpeg", b.as_slice()),
    };

    let mut child = Command::new("wl-copy")
        .arg("--type")
        .arg(mime)
        .stdin(Stdio::piped())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(bytes)?;
    }
    let _ = child.wait()?;
    Ok(())
}

pub fn paste_clipboard() -> Result<()> {
    // Best-effort auto-paste on Wayland using wtype
    let _ = Command::new("wtype")
        .args(["-M", "ctrl", "v", "-m", "ctrl"])
        .spawn();
    Ok(())
}
