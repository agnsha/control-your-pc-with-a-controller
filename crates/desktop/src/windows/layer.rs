use super::either_way;
use model::Vec2;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOREDRAW,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{Result, w};

/// Waits until the screen can take the next picture of something that moves.
/// `last` is when the one before was begun.
pub fn wait_for_picture(last: Instant) {
    // On a fast screen every second picture is left out. That still looks
    // smooth and costs half as much.
    const LEAST: Duration = Duration::from_millis(11);
    const USUAL: Duration = Duration::from_millis(15);
    for _ in 0..4 {
        // SAFETY: a plain call. It comes back with the next picture.
        if last.elapsed() >= LEAST || unsafe { DwmFlush() }.is_err() {
            break;
        }
    }
    if last.elapsed() < LEAST {
        // Nobody keeps time on this PC, as over a remote connection.
        std::thread::sleep(USUAL.saturating_sub(last.elapsed()));
    }
}

/// A see-through picture that floats over all windows.
///
/// Clicks go through it, and it can never get the focus.
#[derive(Debug)]
pub struct Layer {
    window: HWND,
    paper: Option<Paper>,
    shown: bool,
}

/// Memory for a picture that Windows can show.
#[derive(Debug)]
pub(super) struct Paper {
    context: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u32,
    width: u32,
    height: u32,
}

impl Layer {
    /// Makes one, hidden.
    ///
    /// # Errors
    /// If Windows gives no window.
    pub fn new() -> Result<Self> {
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        // SAFETY: constant names; the plain "Static" class exists in every
        // program and handles its own messages.
        let window = unsafe {
            CreateWindowExW(style, w!("Static"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, None, None)?
        };
        Ok(Self { window, paper: None, shown: false })
    }

    /// Shows a picture with its top left corner at a place on the desktop.
    /// `draw` fills in the pixels, `0xAARRGGBB`, with the colours already
    /// multiplied by how solid they are.
    ///
    /// # Errors
    /// If there is no memory for it.
    pub fn show(&mut self, at: Vec2, width: u32, height: u32, draw: impl FnOnce(&mut [u32])) -> Result<()> {
        if width == 0 || height == 0 {
            self.hide();
            return Ok(());
        }
        let fits = |p: &Paper| (p.width, p.height) == (width, height);
        let paper = match self.paper.take().filter(fits) {
            Some(paper) => paper,
            None => Paper::new(width, height)?,
        };
        let paper = self.paper.insert(paper);
        draw(paper.pixels());
        let corner = POINT { x: at.x as i32, y: at.y as i32 };
        let size = SIZE { cx: width as i32, cy: height as i32 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: window, paper and all the places pointed to are alive.
        unsafe {
            UpdateLayeredWindow(
                self.window,
                None,
                Some(&raw const corner),
                Some(&raw const size),
                Some(paper.context),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )?;
        }
        if !self.shown {
            self.shown = true;
            // In front again, in case another window has gone on top since.
            let flags = SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOACTIVATE
                | windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW;
            // SAFETY: the window is alive.
            unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags)? };
        }
        Ok(())
    }

    /// Moves it, with the picture that it shows.
    pub fn move_to(&self, at: Vec2) {
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW;
        // SAFETY: the window is alive.
        if unsafe { SetWindowPos(self.window, None, at.x as i32, at.y as i32, 0, 0, flags) }.is_err() {
            // The next picture is shown in its own place anyway.
        }
    }

    /// Is there something to see?
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        self.shown
    }

    /// Hides it.
    pub fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            // SAFETY: the window is alive. The answer only says whether it
            // was visible before.
            either_way(unsafe { ShowWindow(self.window, SW_HIDE) });
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        // SAFETY: made by `new` on this same thread, which the raw handle
        // keeps this from leaving.
        if unsafe { DestroyWindow(self.window) }.is_err() {
            // It goes away with the program.
        }
    }
}

impl Paper {
    pub(super) fn new(width: u32, height: u32) -> Result<Self> {
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Below zero means that the first row is the top one.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        // SAFETY: `about` describes the size; Windows sets `pixels` to
        // memory of exactly that size, which lives as long as the bitmap.
        unsafe {
            let context = CreateCompatibleDC(None);
            let mut pixels = std::ptr::null_mut();
            let made =
                CreateDIBSection(Some(context), &raw const about, DIB_RGB_COLORS, &raw mut pixels, None, 0);
            let bitmap = match made {
                Ok(bitmap) => bitmap,
                Err(e) => {
                    either_way(DeleteDC(context));
                    return Err(e);
                }
            };
            let before = SelectObject(context, bitmap.into());
            Ok(Self { context, bitmap, before, pixels: pixels.cast(), width, height })
        }
    }

    pub(super) const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub(super) const fn context(&self) -> HDC {
        self.context
    }

    pub(super) fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the bitmap holds width times height pixels of four bytes
        // and is alive as long as `self`.
        unsafe { std::slice::from_raw_parts_mut(self.pixels, self.width as usize * self.height as usize) }
    }
}

impl Drop for Paper {
    fn drop(&mut self) {
        // SAFETY: undoes what `new` did, in the opposite order, once.
        unsafe {
            SelectObject(self.context, self.before);
            // What can't be deleted goes away with the program.
            either_way(DeleteObject(self.bitmap.into()));
            either_way(DeleteDC(self.context));
        }
    }
}
