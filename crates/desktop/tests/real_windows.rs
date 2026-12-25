//! The parts that talk to Windows, tried on Windows itself or on Wine.
#![cfg(windows)]
#![allow(unsafe_code, clippy::unwrap_used)]

use desktop::{Desktop, Happening, Layer, PanelKey, PanelWindow, TextBox, Used, Waker};
use model::{Area, Vec2};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, REG_DWORD, REG_QWORD, RegCloseKey, RegCreateKeyW, RegDeleteTreeW,
    RegOverridePredefKey, RegSetKeyValueW,
};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::System::Threading::{GR_GDIOBJECTS, GR_USEROBJECTS, GetGuiResources};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// Both tests count things that belong to the whole process.
static ALONE: Mutex<()> = Mutex::new(());

/// While this lives, this process has an empty registry of its own in place
/// of the person's, so that no test changes how their PC is set up.
struct OwnRegistry(HKEY);

const SCRATCH: PCWSTR = w!("Software\\Controller app test");

impl OwnRegistry {
    fn new() -> Self {
        let mut key = HKEY::default();
        // SAFETY: a constant name, and a local that is written to.
        unsafe {
            RegCreateKeyW(HKEY_CURRENT_USER, SCRATCH, &raw mut key).ok().unwrap();
            RegOverridePredefKey(HKEY_CURRENT_USER, Some(key)).ok().unwrap();
        }
        Self(key)
    }
}

impl Drop for OwnRegistry {
    fn drop(&mut self) {
        // SAFETY: the key was opened above. Only once the person's registry
        // is back does the name lead to the scratch key.
        unsafe {
            RegOverridePredefKey(HKEY_CURRENT_USER, None).ok().unwrap();
            RegCloseKey(self.0).ok().unwrap();
            RegDeleteTreeW(HKEY_CURRENT_USER, SCRATCH).ok().unwrap();
        }
    }
}

const ICON: [u32; 256] = [0xFF33_66CC; 256];

/// The same without waiting for more.
fn all_that_happens_at_once(desktop: &mut Desktop) -> Vec<Happening> {
    std::iter::from_fn(|| Some(desktop.next(Duration::ZERO)).filter(|next| *next != Happening::Quiet))
        .collect()
}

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
    let mut was_new = Vec::new();
    for _ in 0..2 {
        panel
            .show(|pixels, new| {
                was_new.push(new);
                pixels.fill(0x0022_4466);
                vec![[0, 0, 400, 300]]
            })
            .unwrap();
    }
    assert_eq!(was_new, [true, false]);
    let window = HWND(std::ptr::with_exposed_provenance_mut(panel.id()));
    let pixel = |x: i32, y: i32| {
        // SAFETY: the window is alive, and its drawing place is given back.
        unsafe {
            let on = GetDC(Some(window));
            let colour = GetPixel(on, x, y);
            ReleaseDC(Some(window), on);
            colour.0
        }
    };
    // At once, without another message. Windows keeps red in the low byte.
    assert_eq!(pixel(200, 150), 0x0066_4422);
    panel
        .show(|pixels, _| {
            pixels.fill(0x00FF_FFFF);
            vec![[100, 100, 120, 120]]
        })
        .unwrap();
    assert_eq!((pixel(110, 110), pixel(130, 110)), (0x00FF_FFFF, 0x0066_4422), "only what changed");
    for (dark, back) in [(true, [20, 20, 22]), (false, [240, 240, 244])] {
        panel.colour(dark, back);
    }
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
        (WM_MOUSEWHEEL, (120 << 16) as usize, at(10, 20), Used::Wheel(120)),
        (WM_MOUSEWHEEL, 0xFF88_0000, at(10, 20), Used::Wheel(-120)),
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
fn a_real_text_box_comes_takes_words_and_goes() {
    let _alone = ALONE.lock();
    let mut desktop = Desktop::open(&ICON, "Test").unwrap();
    let mut panel = PanelWindow::new("Box test", &ICON).unwrap();
    panel.open(Area::new(0.0, 0.0, 1200.0, 780.0), 400, 300, 1.0);
    let window = HWND(std::ptr::with_exposed_provenance_mut(panel.id()));
    // SAFETY: a plain question with a constant name.
    let inside = || unsafe { FindWindowExW(Some(window), None, w!("Edit"), None) }.ok();
    let about = TextBox {
        area: Area::new(20.0, 30.0, 220.0, 90.0),
        text: [255, 255, 255],
        back: [28, 28, 30],
        line: 24.0,
    };
    for round in 0..50 {
        panel.text_box(Some(about));
        let there = inside().unwrap();
        panel.text_box(Some(TextBox { area: Area::new(22.0, 30.0, 222.0, 90.0), ..about }));
        assert_eq!(inside(), Some(there), "it moves and keeps its words");
        all_that_happens_at_once(&mut desktop);
        // This is how words get in from the keyboard and from speaking.
        // SAFETY: the box is alive, and the text is a constant.
        unsafe { SendMessageW(there, 0x00C2, Some(WPARAM(0)), Some(LPARAM(w!("hello").as_ptr() as isize))) };
        let heard = all_that_happens_at_once(&mut desktop);
        assert!(heard.contains(&Happening::Panel(Used::Typed)), "{round}: {heard:?}");
        panel.empty_text_box();
        assert!(!all_that_happens_at_once(&mut desktop).contains(&Happening::Panel(Used::Typed)));
        // Escape belongs to the window.
        // SAFETY: the box is alive, and the message carries only numbers.
        unsafe { PostMessageW(Some(there), WM_KEYDOWN, WPARAM(0x1B), LPARAM(0)) }.unwrap();
        let heard = all_that_happens_at_once(&mut desktop);
        assert!(heard.contains(&Happening::Panel(Used::Key(PanelKey::Escape))), "{heard:?}");
        panel.text_box(None);
        assert_eq!(inside(), None);
    }
}

#[test]
fn idle_messages_do_not_keep_the_app_from_looking_around() {
    let _alone = ALONE.lock();
    let mut desktop = Desktop::open(&ICON, "Test").unwrap();
    all_that_happens(&mut desktop);
    // SAFETY: a constant name.
    let window: HWND = unsafe { FindWindowW(w!("ControllerAppHidden"), None) }.unwrap();
    let there = window.0.expose_provenance();
    let chatter = std::thread::spawn(move || {
        for _ in 0..60 {
            let window = HWND(std::ptr::with_exposed_provenance_mut(there));
            // SAFETY: a message without meaning, to a window that may be gone.
            _ = unsafe { PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0)) };
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let began = Instant::now();
    assert_eq!(desktop.next(Duration::from_millis(200)), Happening::Quiet);
    let took = began.elapsed().as_millis();
    assert!((190..600).contains(&took), "it took {took} ms");
    chatter.join().unwrap();
}

#[test]
fn moving_pictures_keep_a_steady_pace() {
    let _alone = ALONE.lock();
    let began = Instant::now();
    let mut last = Instant::now();
    for _ in 0..30 {
        desktop::wait_for_picture(last);
        last = Instant::now();
    }
    let took = began.elapsed().as_millis();
    assert!((250..1_200).contains(&took), "30 pictures took {took} ms");
}

#[test]
fn windows_tells_the_day_and_how_it_should_look() {
    let _alone = ALONE.lock();
    let _own = OwnRegistry::new();
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let there = (seconds / 86_400) as u32;
    assert!((there - 1..=there + 1).contains(&desktop::today()), "{} is not {there}", desktop::today());
    let (key, name) =
        (w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"));
    for light in [0_u32, 1] {
        // SAFETY: names that end with a zero, and a local of the size given.
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some((&raw const light).cast()), 4)
        }
        .ok()
        .unwrap();
        assert_eq!(desktop::taste().dark, light == 0);
    }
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
    let _alone = ALONE.lock();
    let _own = OwnRegistry::new();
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
    let _alone = ALONE.lock();
    let _own = OwnRegistry::new();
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
