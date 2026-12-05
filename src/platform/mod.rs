#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

use anyhow::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardData {
    Text(String),
    ImagePng(Vec<u8>),
    ImageJpeg(Vec<u8>),
}

pub fn read_clipboard() -> Result<Option<ClipboardData>> {
    #[cfg(target_os = "linux")]
    {
        linux::read_clipboard()
    }
    #[cfg(target_os = "macos")]
    {
        macos::read_clipboard()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        Ok(None)
    }
}

pub fn write_clipboard(data: &ClipboardData) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        linux::write_clipboard(data)
    }
    #[cfg(target_os = "macos")]
    {
        macos::write_clipboard(data)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = data;
        Ok(())
    }
}

pub fn paste_clipboard() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        linux::paste_clipboard()
    }
    #[cfg(target_os = "macos")]
    {
        macos::paste_clipboard()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        Ok(())
    }
}
