//! The parts that talk to Windows, tried on Windows itself or on Wine.
#![cfg(windows)]
#![allow(unsafe_code, clippy::unwrap_used)]

use desktop::{Desktop, Happening, Layer, PanelKey, PanelWindow, Used, Waker};
use model::{Area, Vec2};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_QWORD, RegDeleteTreeW, RegSetKeyValueW};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::System::Threading::{GR_GDIOBJECTS, GR_USEROBJECTS, GetGuiResources};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// Both tests count things that belong to the whole process.
static ALONE: Mutex<()> = Mutex::new(());

const ICON: [u32; 256] = [0xFF33_66CC; 256];

fn all_that_happens(desktop: &mut Desktop) -> Vec<Happening> {
    let until = Instant::now() + Duration::from_millis(60);
    let mut all = Vec::new();
    while Instant::now() < until {
        let next = desktop.next(Duration::from_millis(10));
        if next != Happening::Quiet {
            all.push(next);
        }
    }
    all
}

#[test]
fn what_windows_says_is_understood() {
    let _alone = ALONE.lock();
    let mut desktop = Desktop::open(&ICON, "Test").unwrap();
    // SAFETY: a constant name.
    let window: HWND = unsafe { FindWindowW(w!("ControllerAppHidden"), None) }.unwrap();
    all_that_happens(&mut desktop);

    let tray = WM_APP + 1;
    let said = [
        (WM_POWERBROADCAST, PBT_APMSUSPEND as usize, 0, vec![Happening::Away(true)]),
        // Locked while asleep, and awake while still locked: still away.
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK as usize, 0, vec![Happening::Away(true)]),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize, 0, vec![Happening::Away(true)]),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK as usize, 0, vec![Happening::Away(false)]),
        (WM_DISPLAYCHANGE, 32, 0, vec![Happening::ScreensChanged]),
        (WM_SETTINGCHANGE, SPI_SETWORKAREA.0 as usize, 0, vec![Happening::ScreensChanged]),
        (WM_SETTINGCHANGE, 0, 0, vec![]),
        (WM_HOTKEY, 1, 0, vec![Happening::OffKeys]),
        (tray, 1, WM_MOUSEMOVE as isize, vec![]),
        (tray, 1, WM_LBUTTONUP as isize, vec![Happening::ShowPanel]),
        (tray, 1, WM_RBUTTONUP as isize, vec![Happening::IconClicked]),
        (WM_ENDSESSION, 0, 0, vec![]),
        (WM_ENDSESSION, 1, 0, vec![Happening::Close]),
        (WM_CLOSE, 0, 0, vec![Happening::Close]),
    ];
    for (message, about, more, wanted) in said {
        // SAFETY: the window is alive, and these messages carry only numbers.
        unsafe { SendMessageW(window, message, Some(WPARAM(about)), Some(LPARAM(more))) };
        assert_eq!(all_that_happens(&mut desktop), wanted, "message {message:#x} with {about}");
    }

    let waker: Waker = desktop.waker();
    std::thread::spawn(move || waker.wake()).join().unwrap();
    assert_eq!(all_that_happens(&mut desktop), [Happening::Woken]);
}

#[test]
fn floating_pictures_take_no_focus_no_clicks_and_no_memory() {
    let _alone = ALONE.lock();
    let mut desktop = Desktop::open(&ICON, "Test").unwrap();
    // SAFETY: plain window calls with constant names.
    let other = unsafe {
        let style = WS_POPUP | WS_VISIBLE;
        CreateWindowExW(
            WS_EX_TOPMOST,
            w!("Edit"),
            w!("Other"),
            style,
            50,
            50,
            400,
            300,
            None,
            None,
            None,
            None,
        )
    }
    .unwrap();
    all_that_happens(&mut desktop);
    // SAFETY: a plain question.
    let front = || unsafe { GetForegroundWindow() };
    let before = front();
    let mut layer = Layer::new().unwrap();
    let show = |layer: &mut Layer, desktop: &mut Desktop, i: u32| {
        layer.show(Vec2::new(60.0, 60.0), 200 + i % 3, 100, |pixels| pixels.fill(0xFF20_4060)).unwrap();
        desktop.tray.change(&ICON, "Changed");
    };
    show(&mut layer, &mut desktop, 0);
    all_that_happens(&mut desktop);
    assert_eq!(front(), before, "the focus stays where it was");
    // SAFETY: a plain question.
    let under = unsafe { WindowFromPoint(POINT { x: 100, y: 100 }) };
    assert_eq!(under, other, "clicks go through");

    // SAFETY: plain questions about this process.
    let used = || unsafe {
        let me = GetCurrentProcess();
        (GetGuiResources(me, GR_GDIOBJECTS), GetGuiResources(me, GR_USEROBJECTS))
    };
    (0..30).for_each(|i| show(&mut layer, &mut desktop, i));
    let early = used();
    for i in 0..1_500 {
        show(&mut layer, &mut desktop, i);
        if i % 5 == 0 {
            layer.hide();
        }
    }
    let late = used();
    assert!(late.0 <= early.0 + 3 && late.1 <= early.1 + 3, "{early:?} became {late:?}");
}

#[test]
fn a_second_copy_is_refused_until_the_first_ends() {
    let first = desktop::OnlyOne::claim("ControllerAppTest").unwrap();
    assert!(desktop::OnlyOne::claim("ControllerAppTest").is_err());
    drop(first);
    assert!(desktop::OnlyOne::claim("ControllerAppTest").is_ok());
}

#[test]
fn questions_about_the_pc_have_answers() {
    let screen = desktop::screen_at(Vec2::new(10.5, 10.5)).unwrap();
    assert!(screen.all.size().x >= 640.0 && screen.zoom >= 1.0, "{screen:?}");
    assert_eq!(desktop::screen_at(Vec2::new(-90_000.0, 90_000.0)), Some(screen), "the nearest one");
    assert!(desktop::documents().unwrap().is_absolute());
    let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    assert!(desktop::running_programs().contains(&me));
}

#[test]
fn the_window_shows_its_picture_and_tells_what_is_done_with_it() {
    let _alone = ALONE.lock();
    let mut desktop = Desktop::open(&ICON, "Test").unwrap();
    let mut panel = PanelWindow::new("Panel test", &ICON).unwrap();
    assert!(!panel.is_open());
    panel.open(Area::new(0.0, 0.0, 1200.0, 780.0), 400, 300, 1.0);
    assert!(panel.is_open());
    panel.show(|pixels| pixels.fill(0x0022_4466)).unwrap();
    all_that_happens(&mut desktop);
    let window = HWND(std::ptr::with_exposed_provenance_mut(panel.id()));
    let mut inside = windows::Win32::Foundation::RECT::default();
    // SAFETY: the window is alive, and the answer goes to a local.
    unsafe { GetClientRect(window, &raw mut inside) }.unwrap();
    assert_eq!((inside.right, inside.bottom), (400, 300), "the inside has the size that was asked for");

    let at = |x: i32, y: i32| ((y << 16) | (x & 0xFFFF)) as isize;
    for (message, about, more, wanted) in [
        (WM_MOUSEMOVE, 0, at(10, 20), Used::Over(10, 20)),
        (WM_LBUTTONDOWN, 1, at(30, 40), Used::Down(30, 40)),
        (WM_MOUSEMOVE, 1, at(-5, 40), Used::Over(-5, 40)),
        (WM_LBUTTONUP, 0, at(31, 41), Used::Up(31, 41)),
        (WM_KEYDOWN, 0x09, 0, Used::Key(PanelKey::Next)),
        (WM_KEYDOWN, 0x0D, 0, Used::Key(PanelKey::Press)),
        (WM_CLOSE, 0, 0, Used::Closed),
    ] {
        // SAFETY: the window is alive, and these messages carry only numbers.
        unsafe { SendMessageW(window, message, Some(WPARAM(about)), Some(LPARAM(more))) };
        let heard = all_that_happens(&mut desktop);
        assert!(heard.contains(&Happening::Panel(wanted)), "{wanted:?} is not in {heard:?}");
    }
    assert!(!panel.is_open(), "closing hides it");
    panel.open(Area::new(0.0, 0.0, 1200.0, 780.0), 400, 300, 1.0);
    assert!(panel.is_open(), "and it can come back");
}

#[test]
fn a_second_start_shows_the_window_of_the_first() {
    let _alone = ALONE.lock();
    assert!(!desktop::show_the_other(), "there is none yet");
    let mut desktop = Desktop::open(&ICON, "Test").unwrap();
    all_that_happens(&mut desktop);
    assert!(desktop::show_the_other());
    assert_eq!(all_that_happens(&mut desktop), [Happening::ShowPanel]);
}

#[test]
fn starting_with_windows_comes_and_goes() {
    let program = std::env::current_exe().unwrap();
    desktop::start_with_windows(None, "").unwrap();
    assert!(!desktop::starts_with_windows());
    desktop::start_with_windows(Some(&program), "--quiet").unwrap();
    assert!(desktop::starts_with_windows());
    desktop::start_with_windows(None, "").unwrap();
    desktop::start_with_windows(None, "").unwrap();
    assert!(!desktop::starts_with_windows());
}

#[test]
fn whoever_uses_the_microphone_is_found() {
    const USERS: PCWSTR =
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");
    const VOICE: PCWSTR = w!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\Voice"
    );
    let stopped = |when: u64| {
        // SAFETY: names that end with a zero, and a local of the size given.
        unsafe {
            let to = Some((&raw const when).cast());
            RegSetKeyValueW(HKEY_CURRENT_USER, VOICE, w!("LastUsedTimeStop"), REG_QWORD.0, to, 8)
        }
        .ok()
        .unwrap();
    };
    stopped(0);
    assert_eq!(desktop::who_listens(), Some(vec!["Voice".to_owned()]));
    stopped(133_000_000_000);
    assert_eq!(desktop::who_listens(), Some(vec![]));
    // SAFETY: a constant name.
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, USERS) }.ok().unwrap();
    assert_eq!(desktop::who_listens(), None, "an older Windows does not tell");
}
