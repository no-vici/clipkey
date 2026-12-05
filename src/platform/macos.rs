use super::ClipboardData;
use anyhow::Result;

/// macOS stub (ready to extend with arboard or objc2-app-kit NSPasteboard)
pub fn read_clipboard() -> Result<Option<ClipboardData>> {
    Ok(None)
}

pub fn write_clipboard(_data: &ClipboardData) -> Result<()> {
    Ok(())
}

pub fn paste_clipboard() -> Result<()> {
    Ok(())
}
