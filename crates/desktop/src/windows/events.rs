use super::{Tray, Used, either_way, panel, tray};
use std::cell::RefCell;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_P,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EVENT_SYSTEM_FOREGROUND, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW,
    RegisterWindowMessageW, SPI_SETWORKAREA, TranslateMessage, UnregisterClassW, WINDOW_EX_STYLE,
    WINEVENT_OUTOFCONTEXT, WM_CLOSE, WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION,
    WM_HOTKEY, WM_LBUTTONUP, WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_WTSSESSION_CHANGE,
    WNDCLASSW, WS_POPUP, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};
use windows::core::{Error, PCWSTR, Result, w};

/// The kind of window that only listens.
const HIDDEN: PCWSTR = w!("ControllerAppHidden");

/// Set by a second start, for the app that runs already.
const SHOW_PANEL: PCWSTR = w!("ControllerAppShowPanel");

/// Asks the app that runs already to show its window. False when there is
/// none.
pub fn show_the_other() -> bool {
    // SAFETY: a constant name, and the handle is closed once. The app that
    // hears it may come to the front, because the person asked for that.
    unsafe {
        let Ok(ask) = OpenEventW(EVENT_MODIFY_STATE, false, SHOW_PANEL) else { return false };
        if AllowSetForegroundWindow(ASFW_ANY).is_err() {
            // Then it only blinks in the taskbar.
        }
        let ask = Bell(ask);
        SetEvent(ask.0).is_ok()
    }
}

/// Something the app hears from Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happening {
    /// The rest of the app has something new to show.
    Woken,
    /// Nothing happened for a while.
    Quiet,
    /// Another window came to the front.
    OtherWindow,
    /// The PC was locked or is going to sleep, or came back.
    Away(bool),
    /// Screens or their sizes changed.
    ScreensChanged,
    /// Ctrl, Alt, Shift and P were pressed together.
    OffKeys,
    /// The menu of the icon near the clock is wanted.
    IconClicked,
    /// The person does something with the app's window.
    Panel(Used),
    /// The icon was clicked, or the app was started once more: show the
    /// window.
    ShowPanel,
    /// Windows wants the app to end.
    Close,
}

thread_local! {
    /// Windows calls back in the middle of other calls, so what it says is
    /// only noted here and handled afterwards.
    static HEARD: RefCell<Vec<Happening>> = const { RefCell::new(Vec::new()) };
    static ICON_LOST: RefCell<bool> = const { RefCell::new(false) };
    static AWAY: RefCell<(bool, bool)> = const { RefCell::new((false, false)) };
    static TASKBAR_IS_NEW: u32 = {
        // SAFETY: a constant name.
        unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
    };
}

pub(super) fn note(happening: Happening) {
    HEARD.with_borrow_mut(|heard| match (heard.last_mut(), happening) {
        // Several notches at once are one longer turn.
        (Some(Happening::Panel(Used::Wheel(all))), Happening::Panel(Used::Wheel(more))) => {
            *all = all.saturating_add(more);
        }
        // Only where the mouse is now counts.
        (Some(last @ Happening::Panel(Used::Over(..))), Happening::Panel(Used::Over(..))) => {
            *last = happening;
        }
        (Some(last), _) if *last == happening => {}
        _ => heard.push(happening),
    });
}

/// Locked and asleep can overlap; the PC is back when both are over.
fn away(change: impl FnOnce(&mut (bool, bool))) {
    let now = AWAY.with_borrow_mut(|state| {
        change(state);
        state.0 || state.1
    });
    note(Happening::Away(now));
}

/// Wakes the desktop thread from any other thread.
#[derive(Clone, Debug)]
pub struct Waker(Arc<Bell>);

#[derive(Debug)]
struct Bell(HANDLE);

// SAFETY: Windows allows events to be set from every thread.
unsafe impl Send for Bell {}
// SAFETY: as above.
unsafe impl Sync for Bell {}

impl Drop for Bell {
    fn drop(&mut self) {
        // SAFETY: made by `Desktop::open`, and closed once with the last user.
        if unsafe { CloseHandle(self.0) }.is_err() {
            // It closes with the program.
        }
    }
}

impl Waker {
    /// Makes [`Desktop::next`] return [`Happening::Woken`].
    pub fn wake(&self) {
        // SAFETY: the handle is open as long as `self`.
        if unsafe { SetEvent(self.0.0) }.is_err() {
            // The app is closing.
        }
    }
}

/// The app's invisible window, which Windows talks to.
#[derive(Debug)]
pub struct Desktop {
    window: HWND,
    hook: HWINEVENTHOOK,
    bell: Waker,
    /// Set by a second start.
    ask: Bell,
    waiting: std::collections::VecDeque<Happening>,
    /// The icon near the clock.
    pub tray: Tray,
}

impl Desktop {
    /// Starts listening. Must stay on this thread, which the compiler
    /// enforces. `icon` is a square picture, `0xAARRGGBB`.
    ///
    /// # Errors
    /// If Windows refuses.
    pub fn open(icon: &[u32], tip: &str) -> Result<Self> {
        // SAFETY: constant names, and a callback that lives as long as the
        // program. A normal but invisible window, because Windows does not
        // tell others about sleep.
        unsafe {
            let program = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(hear),
                hInstance: program.into(),
                lpszClassName: HIDDEN,
                ..WNDCLASSW::default()
            };
            if RegisterClassW(&raw const class) == 0 {
                return Err(Error::from_thread());
            }
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class.lpszClassName,
                w!("Controller app"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(program.into()),
                None,
            )?;
            let hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(front_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION).is_err() {
                // Locking still blocks what is sent; the app only does not
                // know why.
            }
            let bell = Waker(Arc::new(Bell(CreateEventW(None, false, false, None)?)));
            let ask = Bell(CreateEventW(None, false, false, SHOW_PANEL)?);
            let tray = Tray::new(window, icon, tip)?;
            Ok(Self { window, hook, bell, ask, waiting: std::collections::VecDeque::new(), tray })
        }
    }

    /// Claims Ctrl+Alt+Shift+P. False when another program has it.
    #[must_use]
    pub fn claim_off_keys(&self) -> bool {
        let together = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        // SAFETY: the window is alive.
        unsafe { RegisterHotKey(Some(self.window), 1, together, u32::from(VK_P.0)) }.is_ok()
    }

    /// For other threads, to wake this one.
    #[must_use]
    pub fn waker(&self) -> Waker {
        self.bell.clone()
    }

    /// Waits for the next thing to happen, but not longer than `patience`.
    pub fn next(&mut self, patience: Duration) -> Happening {
        let began = Instant::now();
        loop {
            if let Some(next) = self.waiting.pop_front() {
                return next;
            }
            // Messages that mean nothing to the app must not make it wait
            // for longer.
            let left = patience.saturating_sub(began.elapsed());
            let ms = u32::try_from(left.as_micros().div_ceil(1_000)).unwrap_or(u32::MAX - 1);
            // SAFETY: the handle is open as long as `self`.
            let woken = unsafe {
                MsgWaitForMultipleObjectsEx(
                    Some(&[self.bell.0.0, self.ask.0]),
                    ms,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
            self.hand_out_messages();
            self.waiting.extend(HEARD.with_borrow_mut(std::mem::take));
            if ICON_LOST.with_borrow_mut(std::mem::take) {
                self.tray.put_there();
            }
            match woken.0 {
                0 => self.waiting.push_back(Happening::Woken),
                1 => self.waiting.push_back(Happening::ShowPanel),
                2 if left > Duration::ZERO => {}
                // Time is up, or waiting is impossible.
                _ if self.waiting.is_empty() => self.waiting.push_back(Happening::Quiet),
                _ => {}
            }
        }
    }

    fn hand_out_messages(&self) {
        let mut message = MSG::default();
        // SAFETY: `message` is valid for writing and then holds a message.
        unsafe {
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if !panel::leaves_the_box(&message) {
                    // Only a real text box cares about the letters of it.
                    either_way(TranslateMessage(&raw const message));
                    DispatchMessageW(&raw const message);
                }
            }
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: undoes what `open` did, once, on the same thread.
        unsafe {
            if !self.hook.is_invalid() {
                either_way(UnhookWinEvent(self.hook));
            }
            // Each is tried even if one fails: another program may have the
            // keys. What is left goes away with the program.
            let undone = [
                UnregisterHotKey(Some(self.window), 1),
                WTSUnRegisterSessionNotification(self.window),
                DestroyWindow(self.window),
                UnregisterClassW(HIDDEN, None),
            ];
            drop(undone);
        }
    }
}

/// # Safety
/// Only for Windows to call.
unsafe extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    note(Happening::OtherWindow);
}

/// # Safety
/// Only for Windows to call.
unsafe extern "system" fn hear(window: HWND, message: u32, about: WPARAM, more: LPARAM) -> LRESULT {
    match message {
        WM_HOTKEY => note(Happening::OffKeys),
        tray::CLICKED => match more.0 as u32 {
            WM_LBUTTONUP => note(Happening::ShowPanel),
            WM_RBUTTONUP | WM_CONTEXTMENU => note(Happening::IconClicked),
            _ => {}
        },
        WM_WTSSESSION_CHANGE => match about.0 as u32 {
            WTS_SESSION_LOCK => away(|state| state.0 = true),
            WTS_SESSION_UNLOCK => away(|state| state.0 = false),
            _ => {}
        },
        WM_POWERBROADCAST => {
            match about.0 as u32 {
                PBT_APMSUSPEND => away(|state| state.1 = true),
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => away(|state| state.1 = false),
                _ => {}
            }
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => note(Happening::ScreensChanged),
        WM_SETTINGCHANGE if about.0 as u32 == SPI_SETWORKAREA.0 => note(Happening::ScreensChanged),
        WM_CLOSE => note(Happening::Close),
        WM_ENDSESSION if about.0 != 0 => note(Happening::Close),
        new if TASKBAR_IS_NEW.with(|m| *m == new) => ICON_LOST.with_borrow_mut(|lost| *lost = true),
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(window, message, about, more) },
    }
    LRESULT(0)
}
