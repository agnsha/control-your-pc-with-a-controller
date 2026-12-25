//! The link to Windows, and the only code that can press a key.
#![allow(unsafe_code)]

use crate::send::{Outlet, Stroke, as_set_up, share_of};
use model::PcKey;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_BACK,
    VK_BROWSER_BACK, VK_BROWSER_FORWARD, VK_F, VK_C, VK_CONTROL, VK_D, VK_DOWN, VK_ESCAPE, VK_F5, VK_F11, VK_H, VK_LEFT, VK_LWIN,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MENU, VK_OEM_PERIOD, VK_RETURN,
    VK_RIGHT, VK_SHIFT, VK_SNAPSHOT, VK_T, VK_TAB, VK_UP, VK_V, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
    VK_W, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};

/// Marks what this app sends, so it can tell its own strokes from others.
const FROM_THIS_APP: usize = 0x5041_4431;

/// Sends to Windows.
#[derive(Default)]
pub struct WindowsOutlet {
    ready: Vec<INPUT>,
}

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
        PcKey::NextTrack => (VK_MEDIA_NEXT_TRACK, true),
        PcKey::PreviousTrack => (VK_MEDIA_PREV_TRACK, true),
    }
}
