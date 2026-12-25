//! The other windows on the desktop: which there are, and going to one.

use super::either_way;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SW_RESTORE, SetForegroundWindow,
    ShowWindowAsync, SwitchToThisWindow, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

/// The windows that the taskbar shows, the one used last first: title, and
/// the number that [`go_to_window`] takes. Not this app's own.
#[must_use]
pub fn open_windows() -> Vec<(String, usize)> {
    unsafe extern "system" fn add(window: HWND, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the list below, and lives through the calls.
        let all = unsafe { &mut *(all.0 as *mut Vec<(String, usize)>) };
        if let Some(title) = listed(window) {
            all.push((title, window.0 as usize));
        }
        true.into()
    }
    let mut all: Vec<(String, usize)> = Vec::new();
    // SAFETY: the list lives through the call, which calls back before it ends.
    if unsafe { EnumWindows(Some(add), LPARAM(&raw mut all as isize)) }.is_err() {
        // Then there are only the ones found so far.
    }
    all
}

/// Its title, when it is a window that a person would call open.
fn listed(window: HWND) -> Option<String> {
    let mut title = [0_u16; 256];
    let mut hidden = 0_u32;
    // SAFETY: plain questions about a window, answered to locals of the sizes
    // passed along. A window that has closed since gives zeros.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
        let mut program = 0;
        GetWindowThreadProcessId(window, Some(&raw mut program));
        // Store apps that are asleep count as visible, but are cloaked.
        let asked =
            DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut hidden).cast(), size_of::<u32>() as u32);
        if !IsWindowVisible(window).as_bool()
            || style & WS_EX_TOOLWINDOW.0 != 0
            || (owned && style & WS_EX_APPWINDOW.0 == 0)
            || (asked.is_ok() && hidden != 0)
            || program == GetCurrentProcessId()
        {
            return None;
        }
        let length = GetWindowTextW(window, &mut title);
        let title = String::from_utf16_lossy(title.get(..usize::try_from(length).ok()?)?);
        (!title.is_empty() && !is_desktop(window)).then_some(title)
    }
}

/// The desktop and the taskbar are windows too.
fn is_desktop(window: HWND) -> bool {
    let mut name = [0_u16; 32];
    // SAFETY: the buffer is passed with its length.
    let length = unsafe { GetClassNameW(window, &mut name) };
    let name = String::from_utf16_lossy(name.get(..usize::try_from(length).unwrap_or(0)).unwrap_or_default());
    ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&name.as_str())
}

/// Brings a window from [`open_windows`] to the front.
pub fn go_to_window(window: usize) {
    let window = HWND(window as *mut _);
    // SAFETY: Windows checks the number; one that has closed does nothing.
    unsafe {
        if !IsWindow(Some(window)).as_bool() {
            return;
        }
        if IsIconic(window).as_bool() {
            // Does not wait for a program that hangs.
            either_way(ShowWindowAsync(window, SW_RESTORE));
        }
        // Windows lets only the program in use do this. The other call is
        // what Alt+Tab does.
        if !SetForegroundWindow(window).as_bool() {
            SwitchToThisWindow(window, true);
        }
    }
}
