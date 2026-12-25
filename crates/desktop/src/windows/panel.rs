use super::layer::Paper;
use super::{Happening, either_way, note, tray, wide};
use model::{Area, Vec2};
use std::cell::RefCell;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, GetForegroundWindow, HICON, HTCLIENT,
    ICON_BIG, ICON_SMALL, IDC_ARROW, IsIconic, IsWindowVisible, LoadCursorW, RegisterClassW, SIZE_MINIMIZED,
    SW_HIDE, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetCursor, SetForegroundWindow,
    SetWindowPos, ShowWindow, UnregisterClassW, WINDOW_EX_STYLE, WM_CLOSE, WM_DPICHANGED, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOVE, WM_PAINT, WM_SETCURSOR, WM_SETICON,
    WM_SIZE, WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};
use windows::core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("ControllerAppPanel");
const STYLE: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE =
    windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
        WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0,
    );

/// What a person does with the window. Places are in pixels of its inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Used {
    /// The mouse is here.
    Over(i32, i32),
    /// The mouse has left.
    Away,
    /// The left button went down.
    Down(i32, i32),
    /// It went up.
    Up(i32, i32),
    /// A key on the keyboard.
    Key(PanelKey),
    /// The cross was clicked. The window is hidden by now.
    Closed,
    /// It has moved, or its size has changed.
    Placed,
}

/// Keys that mean something in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // They are what they are called.
pub enum PanelKey {
    Next,
    Before,
    Less,
    More,
    Press,
    Escape,
}

thread_local! {
    /// What the window shows. Windows asks for it whenever it likes.
    static PICTURE: RefCell<Option<Paper>> = const { RefCell::new(None) };
}

/// The app's own window.
#[derive(Debug)]
pub struct PanelWindow {
    window: HWND,
    icon: Option<HICON>,
    size: (u32, u32),
}

impl PanelWindow {
    /// Makes it, hidden.
    ///
    /// # Errors
    /// If Windows gives no window.
    pub fn new(title: &str, icon: &[u32]) -> Result<Self> {
        let title = wide(title);
        // SAFETY: names that end with a zero and live through the calls, and
        // a callback that lives as long as the program.
        let window = unsafe {
            let program = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(answer),
                hInstance: program.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..WNDCLASSW::default()
            };
            // Zero means that it is there from before, which is as good.
            RegisterClassW(&raw const class);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                PCWSTR(title.as_ptr()),
                STYLE,
                0,
                0,
                100,
                100,
                None,
                None,
                Some(program.into()),
                None,
            )?
        };
        let icon = tray::to_icon(icon).ok();
        let dark = windows::core::BOOL::from(true);
        // SAFETY: the window is alive; the setting is a local of the size
        // given. The icon stays until the window is gone.
        unsafe {
            let done = DwmSetWindowAttribute(
                window,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark).cast(),
                size_of_val(&dark) as u32,
            );
            if done.is_err() {
                // An older Windows shows a light title bar.
            }
            if let Some(icon) = icon {
                for which in [ICON_SMALL, ICON_BIG] {
                    let which = WPARAM(which as usize);
                    SendMessageW(window, WM_SETICON, Some(which), Some(LPARAM(icon.0 as isize)));
                }
            }
        }
        Ok(Self { window, icon, size: (0, 0) })
    }

    /// Opens it in the middle of a place, with an inside of this size, and
    /// brings it to the front.
    pub fn open(&mut self, within: Area, width: u32, height: u32, zoom: f32) {
        let mut frame = RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 };
        // SAFETY: the window is alive, and `frame` is a local.
        unsafe {
            if !IsWindowVisible(self.window).as_bool() || self.size != (width, height) {
                let dpi = (zoom * 96.0).round() as u32;
                if AdjustWindowRectExForDpi(&raw mut frame, STYLE, false, WINDOW_EX_STYLE(0), dpi).is_err() {
                    // Then a little of the picture is cut off.
                }
                let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
                let room = within.size();
                let x = within.min.x + ((room.x - w as f32) / 2.0).max(0.0);
                let y = within.min.y + ((room.y - h as f32) / 2.0).max(0.0);
                self.size = (width, height);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                if SetWindowPos(self.window, None, x as i32, y as i32, w, h, flags).is_err() {
                    // It opens where it is.
                }
            }
            let how = if IsIconic(self.window).as_bool() { SW_RESTORE } else { SW_SHOW };
            either_way(ShowWindow(self.window, how));
            // Windows may refuse, and then lets it blink in the taskbar.
            either_way(SetForegroundWindow(self.window));
        }
    }

    /// Can it be seen at all?
    #[must_use]
    pub fn is_open(&self) -> bool {
        // SAFETY: plain questions about a window that is alive.
        unsafe { IsWindowVisible(self.window).as_bool() && !IsIconic(self.window).as_bool() }
    }

    /// Is it the window in use?
    #[must_use]
    pub fn is_in_front(&self) -> bool {
        // SAFETY: a plain question.
        unsafe { GetForegroundWindow() == self.window }
    }

    /// How Windows calls it.
    #[must_use]
    pub fn id(&self) -> usize {
        self.window.0 as usize
    }

    /// The size of its inside.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Where the top left corner of its inside is on the desktop.
    #[must_use]
    pub fn corner(&self) -> Vec2 {
        let mut corner = POINT::default();
        // SAFETY: the window is alive, and the answer goes to a local.
        either_way(unsafe { ClientToScreen(self.window, &raw mut corner) });
        Vec2::new(corner.x as f32, corner.y as f32)
    }

    /// Shows a new picture. `draw` fills in the pixels, `0x00RRGGBB`.
    ///
    /// # Errors
    /// If there is no memory for it.
    pub fn show(&self, draw: impl FnOnce(&mut [u32])) -> Result<()> {
        PICTURE.with_borrow_mut(|picture| -> Result<()> {
            let fits = |p: &Paper| p.size() == self.size;
            let mut paper = match picture.take().filter(fits) {
                Some(paper) => paper,
                None => Paper::new(self.size.0, self.size.1)?,
            };
            draw(paper.pixels());
            *picture = Some(paper);
            Ok(())
        })?;
        // SAFETY: the window is alive.
        either_way(unsafe { InvalidateRect(Some(self.window), None, false) });
        Ok(())
    }
}

impl Drop for PanelWindow {
    fn drop(&mut self) {
        PICTURE.with_borrow_mut(|picture| *picture = None);
        // SAFETY: made by `new` on this same thread, and undone once.
        unsafe {
            let undone = [
                DestroyWindow(self.window),
                self.icon.map_or(Ok(()), |icon| DestroyIcon(icon)),
                UnregisterClassW(CLASS, None),
            ];
            // What is left goes away with the program.
            drop(undone);
        }
    }
}

fn key(code: usize) -> Option<PanelKey> {
    Some(match VIRTUAL_KEY(code as u16) {
        VK_TAB | VK_DOWN => PanelKey::Next,
        VK_UP => PanelKey::Before,
        VK_LEFT => PanelKey::Less,
        VK_RIGHT => PanelKey::More,
        VK_RETURN | VK_SPACE => PanelKey::Press,
        VK_ESCAPE => PanelKey::Escape,
        _ => return None,
    })
}

/// # Safety
/// Only for Windows to call.
unsafe extern "system" fn answer(window: HWND, message: u32, about: WPARAM, more: LPARAM) -> LRESULT {
    // Both halves can be below zero while a button is held.
    let at = || ((more.0 & 0xFFFF) as i16, ((more.0 >> 16) & 0xFFFF) as i16);
    let used = |how: fn(i32, i32) -> Used| {
        let (x, y) = at();
        note(Happening::Panel(how(i32::from(x), i32::from(y))));
    };
    match message {
        WM_PAINT => paint(window),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            let mut leave = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            // SAFETY: `leave` has its size set and lives through the call.
            if unsafe { TrackMouseEvent(&raw mut leave) }.is_err() {
                // Then something stays lit after the mouse has left.
            }
            used(Used::Over);
        }
        WM_MOUSELEAVE => note(Happening::Panel(Used::Away)),
        WM_LBUTTONDOWN => {
            // SAFETY: the window is alive. A slider keeps following the mouse
            // outside the window.
            unsafe { SetCapture(window) };
            used(Used::Down);
        }
        WM_LBUTTONUP => {
            // SAFETY: undoes the line above.
            if unsafe { ReleaseCapture() }.is_err() {
                // It was taken away already.
            }
            used(Used::Up);
        }
        WM_KEYDOWN => {
            if let Some(key) = key(about.0) {
                note(Happening::Panel(Used::Key(key)));
            }
        }
        WM_MOVE | WM_DPICHANGED => note(Happening::Panel(Used::Placed)),
        WM_SIZE if about.0 as u32 != SIZE_MINIMIZED => note(Happening::Panel(Used::Placed)),
        WM_SETCURSOR if (more.0 & 0xFFFF) as u32 == HTCLIENT => {
            // SAFETY: a constant name of Windows' own.
            unsafe { SetCursor(LoadCursorW(None, IDC_ARROW).ok()) };
            return LRESULT(1);
        }
        WM_CLOSE => {
            // SAFETY: the window is alive.
            either_way(unsafe { ShowWindow(window, SW_HIDE) });
            note(Happening::Panel(Used::Closed));
        }
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(window, message, about, more) },
    }
    LRESULT(0)
}

fn paint(window: HWND) {
    let mut about = PAINTSTRUCT::default();
    // SAFETY: inside WM_PAINT, with a local that both calls share. The
    // picture is not being changed, because that happens on this thread too.
    unsafe {
        let to = BeginPaint(window, &raw mut about);
        PICTURE.with_borrow(|picture| {
            if let Some(paper) = picture {
                let (width, height) = paper.size();
                let done =
                    BitBlt(to, 0, 0, width as i32, height as i32, Some(paper.context()), 0, 0, SRCCOPY);
                if done.is_err() {
                    // The next picture may work.
                }
            }
        });
        either_way(EndPaint(window, &raw const about));
    }
}
