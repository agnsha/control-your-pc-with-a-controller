use super::layer::Paper;
use super::{Happening, either_way, note, tray, wide};
use model::{Area, Vec2};
use std::cell::RefCell;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, ClientToScreen, CreateFontW,
    CreateSolidBrush, DEFAULT_CHARSET, DeleteObject, EndPaint, GdiFlush, HBRUSH, HDC, HFONT, InvalidateRect,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, SetBkColor, SetTextColor, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, EN_CHANGE, ES_AUTOVSCROLL, ES_MULTILINE,
    GetForegroundWindow, GetWindowTextLengthW, HICON, HMENU, HTCLIENT, ICON_BIG, ICON_SMALL, IDC_ARROW,
    IsIconic, IsWindowVisible, LoadCursorW, MSG, MoveWindow, RegisterClassW, SIZE_MINIMIZED, SW_HIDE,
    SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetCursor, SetForegroundWindow,
    SetWindowPos, SetWindowTextW, ShowWindow, UnregisterClassW, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLOREDIT, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_MOVE, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_SETICON, WM_SIZE, WNDCLASSW, WS_CAPTION,
    WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE,
};
use windows::core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("ControllerAppPanel");
const STYLE: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE =
    windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
        WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0,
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
    /// The wheel turned, in parts of a notch. A whole one is 120.
    Wheel(i32),
    /// A key on the keyboard.
    Key(PanelKey),
    /// Something stands in the text box now.
    Typed,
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
    /// The real text box, while there is one.
    static BOX: RefCell<Option<Boxed>> = const { RefCell::new(None) };
}

/// A place to type or speak into, with real letters in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextBox {
    /// In pixels of the window's inside.
    pub area: Area,
    /// The colour of its letters, red, green and blue.
    pub text: [u8; 3],
    /// The colour behind them.
    pub back: [u8; 3],
    /// How high a line is, in pixels.
    pub line: f32,
}

#[derive(Debug)]
struct Boxed {
    window: HWND,
    parent: HWND,
    font: HFONT,
    paint: HBRUSH,
    about: TextBox,
}

impl Drop for Boxed {
    fn drop(&mut self) {
        // SAFETY: made by `open_box` on this same thread, and undone once.
        // What can't be undone goes away with the program.
        unsafe {
            drop(DestroyWindow(self.window));
            either_way(DeleteObject(self.font.into()));
            either_way(DeleteObject(self.paint.into()));
        }
    }
}

const fn colour([red, green, blue]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from_le_bytes([red, green, blue, 0]))
}

fn open_box(parent: HWND, about: TextBox) -> Result<Boxed> {
    let style = WS_CHILD.0 | WS_VISIBLE.0 | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32;
    let (at, size) = (about.area.min, about.area.size());
    // SAFETY: constant names, and a parent that is alive.
    unsafe {
        let program = GetModuleHandleW(None)?;
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("Edit"),
            w!(""),
            windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(style),
            at.x as i32,
            at.y as i32,
            size.x as i32,
            size.y as i32,
            Some(parent),
            Some(HMENU::default()),
            Some(program.into()),
            None,
        )?;
        let font = CreateFontW(
            -(about.line * 0.72) as i32,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        SendMessageW(window, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        let paint = CreateSolidBrush(colour(about.back));
        Ok(Boxed { window, parent, font, paint, about })
    }
}

/// Tab and Escape belong to the window, also while the text box has the
/// keyboard. True when the box must not get the message.
pub(super) fn leaves_the_box(message: &MSG) -> bool {
    let code = VIRTUAL_KEY(message.wParam.0 as u16);
    if message.message != WM_KEYDOWN || !matches!(code, VK_TAB | VK_ESCAPE) {
        return false;
    }
    let parent = BOX.with_borrow(|b| b.as_ref().filter(|b| b.window == message.hwnd).map(|b| b.parent));
    let Some(parent) = parent else { return false };
    // SAFETY: the window is alive as long as its box.
    if unsafe { SetFocus(Some(parent)) }.is_err() {
        // Then the box keeps the keyboard, and a click takes it away.
    }
    if let Some(key) = key(message.wParam.0) {
        note(Happening::Panel(Used::Key(key)));
    }
    true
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
        // SAFETY: the window is alive. The icon stays until the window is
        // gone.
        unsafe {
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

    /// Colours the title bar, `back` as red, green and blue.
    pub fn colour(&self, dark: bool, back: [u8; 3]) {
        let set = |what: DWMWINDOWATTRIBUTE, to: u32| {
            // SAFETY: the window is alive; the setting is a local of the size
            // given.
            let done = unsafe {
                DwmSetWindowAttribute(self.window, what, (&raw const to).cast(), size_of::<u32>() as u32)
            };
            if done.is_err() {
                // An older Windows has a title bar in its own colour.
            }
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark));
        set(DWMWA_CAPTION_COLOR, colour(back).0);
    }

    /// Puts a real text box there, or takes it away. A new one is empty and
    /// has the keyboard.
    pub fn text_box(&self, wanted: Option<TextBox>) {
        let before = BOX.with_borrow(|b| b.as_ref().map(|b| b.about));
        if before == wanted {
            return;
        }
        let same_look = matches!((before, wanted), (Some(a), Some(b))
            if (a.text, a.back, a.line) == (b.text, b.back, b.line));
        if let (true, Some(wanted)) = (same_look, wanted) {
            // Moving it makes Windows ask for its colours, so the cell must
            // be free by then.
            let window = BOX.with_borrow_mut(|b| {
                b.as_mut().map(|b| {
                    b.about = wanted;
                    b.window
                })
            });
            let (at, size) = (wanted.area.min, wanted.area.size());
            let place = [at.x, at.y, size.x, size.y].map(|n| n as i32);
            if let Some(window) = window
                // SAFETY: the box is alive.
                && unsafe { MoveWindow(window, place[0], place[1], place[2], place[3], true) }.is_err()
            {
                // It is a little beside its place.
            }
            return;
        }
        // Closing it makes Windows talk to the parent, so nothing may hold
        // the cell meanwhile.
        let old = BOX.with_borrow_mut(Option::take);
        drop(old);
        let Some(wanted) = wanted else { return };
        let Ok(new) = open_box(self.window, wanted) else {
            // Without it the guide can still be left.
            return;
        };
        let window = new.window;
        BOX.with_borrow_mut(|b| *b = Some(new));
        // SAFETY: the box is alive.
        if unsafe { SetFocus(Some(window)) }.is_err() {
            // A click into it does the same.
        }
    }

    /// Empties the text box.
    pub fn empty_text_box(&self) {
        if let Some(window) = BOX.with_borrow(|b| b.as_ref().map(|b| b.window)) {
            // SAFETY: the box is alive, and the text is a constant.
            if unsafe { SetWindowTextW(window, w!("")) }.is_err() {
                // The old words stay in it.
            }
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

    /// Shows a new picture. `draw` fills in the pixels, `0x00RRGGBB`, and
    /// answers with the places that it changed, as left, top, right and
    /// bottom. It hears whether the paper is new and has nothing on it yet.
    ///
    /// # Errors
    /// If there is no memory for it.
    pub fn show(&self, draw: impl FnOnce(&mut [u32], bool) -> Vec<[i32; 4]>) -> Result<()> {
        let changed = PICTURE.with_borrow_mut(|picture| -> Result<Vec<[i32; 4]>> {
            let fits = |p: &Paper| p.size() == self.size;
            let (mut paper, new) = match picture.take().filter(fits) {
                Some(paper) => (paper, false),
                None => (Paper::new(self.size.0, self.size.1)?, true),
            };
            let changed = draw(paper.pixels(), new);
            *picture = Some(paper);
            Ok(if new { vec![[0, 0, self.size.0 as i32, self.size.1 as i32]] } else { changed })
        })?;
        for [left, top, right, bottom] in changed {
            let part = RECT { left, top, right, bottom };
            // SAFETY: the window is alive, and `part` is a local.
            either_way(unsafe { InvalidateRect(Some(self.window), Some(&raw const part), false) });
        }
        // SAFETY: the window is alive. Without this Windows would paint only
        // once nothing else is left to do.
        either_way(unsafe { UpdateWindow(self.window) });
        // SAFETY: a plain call. Drawing may be saved up, and must not be when
        // this was the last picture for a while.
        either_way(unsafe { GdiFlush() });
        Ok(())
    }
}

impl Drop for PanelWindow {
    fn drop(&mut self) {
        PICTURE.with_borrow_mut(|picture| *picture = None);
        drop(BOX.with_borrow_mut(Option::take));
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
    // SAFETY: a plain question. Below zero means that it is down.
    let back = || unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
    Some(match VIRTUAL_KEY(code as u16) {
        VK_TAB if back() => PanelKey::Before,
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
            unsafe {
                SetCapture(window);
                // A text box gives the keyboard back.
                if SetFocus(Some(window)).is_err() {
                    // Then keys go on into the box.
                }
            }
            used(Used::Down);
        }
        WM_LBUTTONUP => {
            // SAFETY: undoes the line above.
            if unsafe { ReleaseCapture() }.is_err() {
                // It was taken away already.
            }
            used(Used::Up);
        }
        WM_MOUSEWHEEL => {
            let turned = ((about.0 >> 16) & 0xFFFF) as i16;
            note(Happening::Panel(Used::Wheel(i32::from(turned))));
        }
        WM_COMMAND if (about.0 >> 16) as u32 == EN_CHANGE => {
            let from = HWND(std::ptr::with_exposed_provenance_mut(more.0 as usize));
            // SAFETY: a plain question about the box that sent this.
            if unsafe { GetWindowTextLengthW(from) } > 0 {
                note(Happening::Panel(Used::Typed));
            }
        }
        WM_CTLCOLOREDIT => {
            let on = HDC(std::ptr::with_exposed_provenance_mut(about.0));
            return BOX.with_borrow(|b| {
                let Some(b) = b else { return LRESULT(0) };
                // SAFETY: Windows gives the place to draw on, and the paint
                // lives as long as the box.
                unsafe {
                    SetTextColor(on, colour(b.about.text));
                    SetBkColor(on, colour(b.about.back));
                }
                LRESULT(b.paint.0 as isize)
            });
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
                let RECT { left, top, right, bottom } = about.rcPaint;
                let (width, height) = (right - left, bottom - top);
                let done = BitBlt(to, left, top, width, height, Some(paper.context()), left, top, SRCCOPY);
                if done.is_err() {
                    // The next picture may work.
                }
            }
        });
        either_way(EndPaint(window, &raw const about));
    }
}
