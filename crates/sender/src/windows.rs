//! The link to Windows, and the only code that can press a key.
#![allow(unsafe_code)]

use crate::send::{Outlet, Stroke, as_set_up, share_of};
use model::{FROM_THIS_APP, PcKey};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_BACK,
    VK_BROWSER_BACK, VK_BROWSER_FORWARD, VK_C, VK_CONTROL, VK_D, VK_DOWN, VK_ESCAPE, VK_F, VK_F5, VK_F11,
    VK_H, VK_LEFT, VK_LWIN, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MENU, VK_NEXT,
    VK_OEM_PERIOD, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SNAPSHOT, VK_T, VK_TAB, VK_UP, VK_V,
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, VK_W, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongW,
    GetWindowRect, IsZoomed, PostMessageW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
    SetWindowPos, ShowWindow, WM_CLOSE, WS_THICKFRAME,
};

/// Sends to Windows.
#[derive(Default)]
pub struct WindowsOutlet {
    ready: Vec<INPUT>,
    carried: Option<Carried>,
}

/// A window that is being moved. Its program may take a moment to follow, so
/// what counts is where it was sent last and not where it is.
#[derive(Clone, Copy)]
struct Carried {
    window: HWND,
    to: RECT,
    when: Instant,
}

/// After this long it may have gone elsewhere by itself.
const CARRIED_FOR: Duration = Duration::from_millis(400);

impl std::fmt::Debug for WindowsOutlet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WindowsOutlet")
    }
}

impl Outlet for WindowsOutlet {
    fn send(&mut self, strokes: &[Stroke]) -> usize {
        self.ready.clear();
        // SAFETY: always callable.
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        self.ready.extend(strokes.iter().map(|s| input(as_set_up(*s, swapped))));
        // Zero while the PC is locked. For windows that run as administrator
        // Windows drops them and says nothing; the watcher tells of these.
        // SAFETY: the slice holds complete inputs of the size given.
        unsafe { SendInput(&self.ready, size_of::<INPUT>() as i32) as usize }
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        let mut at = POINT::default();
        // SAFETY: `at` is valid for writing.
        unsafe { GetCursorPos(&raw mut at) }.ok().map(|()| (at.x, at.y))
    }

    // Not Alt+F4: on the desktop those keys ask to shut the PC down.
    fn close_window(&mut self) {
        // SAFETY: plain calls; a window that has gone ignores the message.
        unsafe {
            let window = GetForegroundWindow();
            if !is_shell(window) && PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).is_err() {
                // Run by an administrator, or there is none; nothing closes.
            }
        }
    }

    fn carry_window(&mut self, by: (i32, i32), grow: (i32, i32)) {
        // SAFETY: a plain question.
        let window = unsafe { GetForegroundWindow() };
        let now = Instant::now();
        let before = self.carried.filter(|c| c.window == window && now.duration_since(c.when) < CARRIED_FOR);
        let Some(at) = before.map(|c| c.to).or_else(|| can_be_carried(window)) else { return };
        // SAFETY: plain questions about a window.
        let sizes = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & WS_THICKFRAME.0 != 0;
        let to = carry(at, by, if sizes { grow } else { (0, 0) }, whole_desktop());
        self.carried = Some(Carried { window, to, when: now });
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        let (width, height) = (to.right - to.left, to.bottom - to.top);
        // SAFETY: a window that has closed since only gives an error.
        if unsafe { SetWindowPos(window, None, to.left, to.top, width, height, flags) }.is_err() {
            // It belongs to an administrator, or is gone.
            self.carried = None;
        }
    }
}

/// Where a window is, if a person would call it one. The desktop and the
/// taskbar stay where they are.
fn can_be_carried(window: HWND) -> Option<RECT> {
    let mut at = RECT::default();
    if is_shell(window) {
        return None;
    }
    // SAFETY: the answers go to locals; a window that is gone gives none.
    unsafe {
        if IsZoomed(window).as_bool() {
            // As with a mouse: it leaves the edges when it is moved.
            let _was_visible = ShowWindow(window, SW_RESTORE);
        }
        GetWindowRect(window, &raw mut at).ok()?;
    }
    Some(at)
}

/// The desktop, the taskbar, or no window at all.
fn is_shell(window: HWND) -> bool {
    let mut name = [0_u16; 64];
    // SAFETY: the buffer is passed with its length.
    let long = unsafe { GetClassNameW(window, &mut name) };
    let long = usize::try_from(long).unwrap_or(0);
    let name = String::from_utf16_lossy(name.get(..long).unwrap_or_default());
    long == 0 || ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&&*name)
}

fn whole_desktop() -> RECT {
    // SAFETY: always callable.
    let [left, top, width, height] =
        [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
            .map(|what| unsafe { GetSystemMetrics(what) });
    RECT { left, top, right: left + width, bottom: top + height }
}

/// Moves and sizes a place, and keeps enough of it on the desktop to get it
/// back.
fn carry(at: RECT, by: (i32, i32), grow: (i32, i32), desktop: RECT) -> RECT {
    const LEAST: (i32, i32) = (320, 200);
    const SEEN: i32 = 120;
    let width = at.right - at.left;
    let height = at.bottom - at.top;
    let wide = (width + grow.0).clamp(LEAST.0.min(width), (desktop.right - desktop.left).max(width));
    let high = (height + grow.1).clamp(LEAST.1.min(height), (desktop.bottom - desktop.top).max(height));
    let left = (at.left + by.0).clamp(desktop.left - wide + SEEN, (desktop.right - SEEN).max(desktop.left));
    let top = (at.top + by.1).clamp(desktop.top, (desktop.bottom - SEEN / 2).max(desktop.top));
    RECT { left, top, right: left + wide, bottom: top + high }
}

fn input(stroke: Stroke) -> INPUT {
    match stroke {
        Stroke::Key(key, down) => match button(key) {
            Some((press, release)) => mouse(if down { press } else { release }, 0, (0, 0)),
            None => {
                let (code, extended) = key_code(key);
                keyboard(code, extended, down)
            }
        },
        Stroke::Backspace(down) => keyboard(VK_BACK, false, down),
        Stroke::Letter(unit, down) => {
            let up = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
            raw_key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | up)
        }
        Stroke::MoveTo(x, y) => {
            // SAFETY: always callable.
            let [left, top, width, height] =
                [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
                    .map(|what| unsafe { GetSystemMetrics(what) });
            let at = (share_of(x, left, width), share_of(y, top, height));
            mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, 0, at)
        }
        Stroke::Wheel(by) => mouse(MOUSEEVENTF_WHEEL, by, (0, 0)),
        Stroke::WheelSideways(by) => mouse(MOUSEEVENTF_HWHEEL, by, (0, 0)),
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, wheel: i32, (dx, dy): (i32, i32)) -> INPUT {
    let mi = MOUSEINPUT {
        dx,
        dy,
        // Windows reads the wheel back as a signed number.
        mouseData: wheel.cast_unsigned(),
        dwFlags: flags,
        time: 0,
        dwExtraInfo: FROM_THIS_APP,
    };
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

fn keyboard(code: VIRTUAL_KEY, extended: bool, down: bool) -> INPUT {
    // Some programs look only at the place of the key on the keyboard.
    // SAFETY: always callable.
    let place = unsafe { MapVirtualKeyW(u32::from(code.0), MAPVK_VK_TO_VSC) } as u16;
    let extended = if extended { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    let up = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
    raw_key(code, place, extended | up)
}

fn raw_key(code: VIRTUAL_KEY, place: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let ki = KEYBDINPUT { wVk: code, wScan: place, dwFlags: flags, time: 0, dwExtraInfo: FROM_THIS_APP };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

/// The two halves of a click, for mouse buttons.
#[allow(clippy::wildcard_enum_match_arm)] // All others are on the keyboard.
fn button(key: PcKey) -> Option<(MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS)> {
    match key {
        PcKey::MouseLeft => Some((MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)),
        PcKey::MouseRight => Some((MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)),
        PcKey::MouseMiddle => Some((MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP)),
        _ => None,
    }
}

/// The code of a key, and whether it is one of those that were added to the
/// first PC keyboards later and need to be marked.
fn key_code(key: PcKey) -> (VIRTUAL_KEY, bool) {
    match key {
        PcKey::MouseLeft | PcKey::MouseRight | PcKey::MouseMiddle => (VIRTUAL_KEY(0), false),
        PcKey::Enter => (VK_RETURN, false),
        PcKey::Escape => (VK_ESCAPE, false),
        PcKey::Tab => (VK_TAB, false),
        PcKey::Shift => (VK_SHIFT, false),
        PcKey::Ctrl => (VK_CONTROL, false),
        PcKey::Alt => (VK_MENU, false),
        PcKey::Windows => (VK_LWIN, true),
        PcKey::Up => (VK_UP, true),
        PcKey::Down => (VK_DOWN, true),
        PcKey::Left => (VK_LEFT, true),
        PcKey::Right => (VK_RIGHT, true),
        PcKey::PrintScreen => (VK_SNAPSHOT, true),
        PcKey::Back => (VK_BROWSER_BACK, true),
        PcKey::VolumeUp => (VK_VOLUME_UP, true),
        PcKey::VolumeDown => (VK_VOLUME_DOWN, true),
        PcKey::Mute => (VK_VOLUME_MUTE, true),
        PcKey::PlayPause => (VK_MEDIA_PLAY_PAUSE, true),
        PcKey::Period => (VK_OEM_PERIOD, false),
        PcKey::H => (VK_H, false),
        PcKey::W => (VK_W, false),
        PcKey::Backspace => (VK_BACK, false),
        PcKey::C => (VK_C, false),
        PcKey::D => (VK_D, false),
        PcKey::T => (VK_T, false),
        PcKey::V => (VK_V, false),
        PcKey::Z => (VK_Z, false),
        PcKey::F5 => (VK_F5, false),
        PcKey::F11 => (VK_F11, false),
        PcKey::Forward => (VK_BROWSER_FORWARD, true),
        PcKey::F => (VK_F, false),
        PcKey::PageUp => (VK_PRIOR, true),
        PcKey::PageDown => (VK_NEXT, true),
        PcKey::NextTrack => (VK_MEDIA_NEXT_TRACK, true),
        PcKey::PreviousTrack => (VK_MEDIA_PREV_TRACK, true),
        // End, Home, Insert and Delete are among those added later.
        PcKey::Vk(code) => (VIRTUAL_KEY(u16::from(code)), matches!(code, 0x23 | 0x24 | 0x2D | 0x2E)),
    }
}
