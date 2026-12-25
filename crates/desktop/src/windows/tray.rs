use super::{either_way, wide};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, HICON,
    ICONINFO, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, SetForegroundWindow, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP,
};
use windows::core::{BOOL, PCWSTR, Result};

/// What Windows sends when the icon is clicked.
pub(super) const CLICKED: u32 = WM_APP + 1;

/// One line of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Something to pick.
    Pick {
        /// What it says.
        text: String,
        /// With a tick in front.
        ticked: bool,
    },
    /// Only to read.
    Note(String),
    /// A thin line.
    Line,
}

/// The icon near the clock.
#[derive(Debug)]
pub struct Tray {
    window: HWND,
    icon: HICON,
    tip: String,
}

impl Tray {
    /// Puts the icon there. `pixels` is a square picture, `0xAARRGGBB`.
    ///
    /// # Errors
    /// If the picture can't be used.
    pub(super) fn new(window: HWND, pixels: &[u32], tip: &str) -> Result<Self> {
        let tray = Self { window, icon: to_icon(pixels)?, tip: tip.to_owned() };
        tray.put_there();
        Ok(tray)
    }

    /// Does nothing when the taskbar is not there yet. Windows tells when it
    /// is, and then this is called again.
    pub(super) fn put_there(&self) {
        let mut about = self.about();
        about.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        about.uCallbackMessage = CLICKED;
        about.hIcon = self.icon;
        copy_text(&self.tip, &mut about.szTip);
        // SAFETY: `about` has its size set and lives through the call.
        either_way(unsafe { Shell_NotifyIconW(NIM_ADD, &raw const about) });
    }

    /// Changes the picture and the words shown on hovering.
    pub fn change(&mut self, pixels: &[u32], tip: &str) {
        let Ok(icon) = to_icon(pixels) else { return };
        let old = std::mem::replace(&mut self.icon, icon);
        self.tip = tip.to_owned();
        let mut about = self.about();
        about.uFlags = NIF_ICON | NIF_TIP;
        about.hIcon = self.icon;
        copy_text(tip, &mut about.szTip);
        // SAFETY: as above; the old icon is no longer shown after it.
        unsafe {
            either_way(Shell_NotifyIconW(NIM_MODIFY, &raw const about));
            if DestroyIcon(old).is_err() {
                // It goes away with the program.
            }
        }
    }

    /// Shows a message from the icon.
    pub fn tell(&self, title: &str, text: &str) {
        let mut about = self.about();
        about.uFlags = NIF_INFO;
        copy_text(title, &mut about.szInfoTitle);
        copy_text(text, &mut about.szInfo);
        // SAFETY: as above.
        either_way(unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const about) });
    }

    /// Opens the menu at the pointer and waits. Returns the place of the line
    /// that was picked.
    #[must_use]
    pub fn ask(&self, entries: &[Entry]) -> Option<usize> {
        // SAFETY: the menu lives until it is destroyed below; every text ends
        // with a zero and is copied by Windows.
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (i, entry) in entries.iter().enumerate() {
                let added = match entry {
                    Entry::Pick { text, ticked } => {
                        let text = wide(text);
                        let tick = if *ticked { MF_CHECKED } else { MF_STRING };
                        // Zero means that nothing was picked.
                        AppendMenuW(menu, MF_STRING | tick, i + 1, PCWSTR(text.as_ptr()))
                    }
                    Entry::Note(text) => {
                        let text = wide(text);
                        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, PCWSTR(text.as_ptr()))
                    }
                    Entry::Line => AppendMenuW(menu, MF_SEPARATOR, 0, None),
                };
                if added.is_err() {
                    // A shorter menu is better than none.
                }
            }
            let mut at = POINT::default();
            if GetCursorPos(&raw mut at).is_err() {
                at = POINT::default();
            }
            // Without this the menu stays open when clicking elsewhere.
            either_way(SetForegroundWindow(self.window));
            let BOOL(picked) = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                at.x,
                at.y,
                None,
                self.window,
                None,
            );
            if DestroyMenu(menu).is_err() {
                // It goes away with the program.
            }
            usize::try_from(picked).ok()?.checked_sub(1)
        }
    }

    fn about(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            ..NOTIFYICONDATAW::default()
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let about = self.about();
        // SAFETY: as above; the icon is no longer shown after it.
        unsafe {
            either_way(Shell_NotifyIconW(NIM_DELETE, &raw const about));
            if DestroyIcon(self.icon).is_err() {
                // It goes away with the program.
            }
        }
    }
}

/// Copies as much as fits, and always leaves a zero at the end.
fn copy_text(text: &str, into: &mut [u16]) {
    let room = into.len().saturating_sub(1);
    for (to, from) in into.iter_mut().take(room).zip(text.encode_utf16()) {
        *to = from;
    }
}

fn to_icon(pixels: &[u32]) -> Result<HICON> {
    let side = pixels.len().isqrt() as i32;
    let used = pixels.get(..(side * side) as usize).unwrap_or_default();
    // Not used for pictures that say themselves how solid they are, but it
    // must be there: one bit a pixel, rows filled up to 16 bits.
    let mask = vec![0_u8; (side as usize).div_ceil(16) * 2 * side as usize];
    // SAFETY: both pictures are as large as said. Windows copies them into
    // the icon, so they can go afterwards.
    unsafe {
        let colors = CreateBitmap(side, side, 1, 32, Some(used.as_ptr().cast()));
        let mask = CreateBitmap(side, side, 1, 1, Some(mask.as_ptr().cast()));
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: colors,
            ..ICONINFO::default()
        });
        if !DeleteObject(colors.into()).as_bool() || !DeleteObject(mask.into()).as_bool() {
            // They go away with the program.
        }
        icon
    }
}
