//! Text to and from the clipboard, only when the person asks in the window.

use super::events::Desktop;
use super::wide;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};

/// Windows' number for text on the clipboard.
const TEXT: u32 = 13;
/// More than this is not what the app is looking for.
const MOST: usize = 100_000;

/// Closes the clipboard again, however the work went.
struct Open;

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: only made after it was opened.
        if unsafe { CloseClipboard() }.is_err() {
            // It was closed already.
        }
    }
}

impl Desktop {
    fn open_clipboard(&self) -> Option<Open> {
        // SAFETY: the window is alive.
        unsafe { OpenClipboard(Some(self.window)) }.ok().map(|()| Open)
    }

    /// Puts text on the clipboard. False when another program has it.
    #[must_use]
    pub fn copy_text(&self, text: &str) -> bool {
        let text = wide(text);
        let Some(_open) = self.open_clipboard() else { return false };
        // SAFETY: the block is as large as what is copied into it, and is
        // Windows' own from the moment that it takes it.
        unsafe {
            if EmptyClipboard().is_err() {
                return false;
            }
            let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, size_of_val(text.as_slice())) else { return false };
            let to = GlobalLock(block).cast::<u16>();
            if !to.is_null() {
                to.copy_from_nonoverlapping(text.as_ptr(), text.len());
                // An error here only says that no lock is left.
                drop(GlobalUnlock(block));
                if SetClipboardData(TEXT, Some(HANDLE(block.0))).is_ok() {
                    return true;
                }
            }
            drop(GlobalFree(Some(block)));
        }
        false
    }

    /// The text on the clipboard, if there is any.
    #[must_use]
    pub fn paste_text(&self) -> Option<String> {
        let _open = self.open_clipboard()?;
        // SAFETY: the block stays Windows' own and is only read, no further
        // than it is long.
        unsafe {
            let block = HGLOBAL(GetClipboardData(TEXT).ok()?.0);
            let from = GlobalLock(block).cast::<u16>();
            if from.is_null() {
                return None;
            }
            let length = (GlobalSize(block) / 2).min(MOST);
            let text = std::slice::from_raw_parts(from, length);
            let end = text.iter().position(|unit| *unit == 0).unwrap_or(length);
            let text = text.get(..end).map(String::from_utf16_lossy);
            drop(GlobalUnlock(block));
            text
        }
    }
}
