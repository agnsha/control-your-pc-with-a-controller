use crate::is_game;
use model::{Area, Vec2};
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};
use windows::core::{BOOL, PWSTR};

/// The window that gets what is typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Front {
    /// Which one. The number means nothing outside this run.
    pub window: usize,
    /// It belongs to a game.
    pub game: bool,
    /// It runs as administrator, so Windows drops everything sent to it by
    /// programs that don't.
    pub out_of_reach: bool,
    /// The file name of its program, in small letters.
    pub program: String,
    /// It fills a whole screen, with nothing around it.
    pub fills_screen: bool,
}

/// Looks at the window in front. `None` when there is none, or when it is
/// one of this app's own.
#[must_use]
pub fn front() -> Option<Front> {
    // SAFETY: plain questions; a window that has closed since gives zero.
    let (window, program) = unsafe {
        let window = GetForegroundWindow();
        let mut program = 0;
        GetWindowThreadProcessId(window, Some(&raw mut program));
        if window.is_invalid() || program == 0 || program == GetCurrentProcessId() {
            return None;
        }
        (window, program)
    };
    let path = program_path(program).unwrap_or_default();
    Some(Front {
        window: window.0 as usize,
        game: full_screen_game() || is_game(&path),
        program: path.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase(),
        fills_screen: fills_screen(window),
        out_of_reach: !runs_as_admin(None).unwrap_or(false) && runs_as_admin(Some(program)).unwrap_or(false),
    })
}

/// A window that is only enlarged still has a title bar, or leaves room for
/// the taskbar.
fn fills_screen(window: HWND) -> bool {
    let mut area = RECT::default();
    // SAFETY: a plain question, answered to a local; a window that has closed
    // since gives an error.
    let known = unsafe { GetWindowRect(window, &raw mut area) }.is_ok();
    let middle = Vec2::new((area.left + area.right) as f32 / 2.0, (area.top + area.bottom) as f32 / 2.0);
    known
        && screen_at(middle).is_some_and(|screen| {
            screen.all == Area::new(area.left as f32, area.top as f32, area.right as f32, area.bottom as f32)
        })
}

fn full_screen_game() -> bool {
    // SAFETY: a plain question.
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| state == QUNS_RUNNING_D3D_FULL_SCREEN)
}

/// Closes a handle when it is no longer needed.
struct Open(HANDLE);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: only made from handles that were just opened.
        if unsafe { CloseHandle(self.0) }.is_err() {
            // It closes with the program.
        }
    }
}

fn program_path(program: u32) -> Option<String> {
    // SAFETY: the buffer is valid, and its length is passed along and set to
    // what was written.
    unsafe {
        let open = Open(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, program).ok()?);
        let mut path = [0_u16; 1024];
        let mut length = path.len() as u32;
        QueryFullProcessImageNameW(open.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length)
            .ok()?;
        path.get(..length as usize).map(String::from_utf16_lossy)
    }
}

/// `None` asks about this app itself.
fn runs_as_admin(program: Option<u32>) -> Option<bool> {
    // SAFETY: the answer is written to a local of the size passed along.
    unsafe {
        let mut token = HANDLE::default();
        let opened = match program {
            None => OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token),
            Some(id) => {
                let open = Open(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
                OpenProcessToken(open.0, TOKEN_QUERY, &raw mut token)
            }
        };
        if let Err(e) = opened {
            // Being refused is itself the answer.
            return Some(e.code() == ERROR_ACCESS_DENIED.to_hresult());
        }
        let token = Open(token);
        let mut answer = TOKEN_ELEVATION::default();
        let mut length = 0;
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&raw mut answer).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &raw mut length,
        )
        .ok()?;
        Some(answer.TokenIsElevated != 0)
    }
}

/// One screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// All of it.
    pub all: Area,
    /// Without the taskbar.
    pub free: Area,
    /// How much Windows enlarges things on it; 1 is not at all.
    pub zoom: f32,
}

/// The screen at this place of the desktop, or the nearest one.
#[must_use]
pub fn screen_at(place: Vec2) -> Option<Screen> {
    let to_area = |r: RECT| Area::new(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..MONITORINFO::default() };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: the answers are written to locals, one with its size set.
    unsafe {
        let screen = MonitorFromPoint(
            POINT { x: place.x.floor() as i32, y: place.y.floor() as i32 },
            MONITOR_DEFAULTTONEAREST,
        );
        GetMonitorInfoW(screen, &raw mut about).ok().ok()?;
        if GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut same).is_err() {
            dpi = 96;
        }
    }
    Some(Screen { all: to_area(about.rcMonitor), free: to_area(about.rcWork), zoom: dpi as f32 / 96.0 })
}

/// All of the screen after the one at this place, going from left to right and
/// round again.
#[must_use]
pub fn screen_after(place: Vec2) -> Option<Area> {
    unsafe extern "system" fn add(_: HMONITOR, _: HDC, area: *mut RECT, all: LPARAM) -> BOOL {
        // SAFETY: Windows passes a place, and `all` is the list below.
        unsafe {
            let area = *area;
            let all = &mut *(all.0 as *mut Vec<RECT>);
            all.push(area);
        }
        true.into()
    }
    let mut all: Vec<RECT> = Vec::new();
    // SAFETY: the list lives through the call, which calls back before it ends.
    unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut all as isize)) }.ok().ok()?;
    all.sort_by_key(|r| (r.left, r.top));
    let (x, y) = (place.x.floor() as i32, place.y.floor() as i32);
    let here = all.iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)?;
    let r = all.get((here + 1) % all.len())?;
    Some(Area::new(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32))
}
