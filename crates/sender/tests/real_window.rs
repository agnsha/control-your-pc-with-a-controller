//! Types and clicks into a real window of this test. Runs on Windows only.
#![cfg(windows)]
#![allow(unsafe_code, clippy::unwrap_used)]

use model::{Action, PcKey, TextEdit, Vec2};
use sender::{Outlet, Sender, WindowsOutlet};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// They all use the one mouse and keyboard.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Waits for the others, and counts pixels as the app does on scaled screens.
fn alone() -> impl Drop {
    static AWARE: std::sync::Once = std::sync::Once::new();
    // SAFETY: a plain call, before the first window.
    AWARE.call_once(|| {
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.unwrap();
    });
    ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Handles window messages for a moment.
fn let_windows_work() {
    let until = Instant::now() + Duration::from_millis(150);
    let mut message = MSG::default();
    while Instant::now() < until {
        // SAFETY: plain message calls with a valid message.
        unsafe {
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if TranslateMessage(&raw const message).as_bool() {
                    // A letter was made from a key.
                }
                DispatchMessageW(&raw const message);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn text_of(window: HWND) -> String {
    let mut letters = [0_u16; 200];
    // SAFETY: the buffer is valid and its length is passed along.
    let count = unsafe { GetWindowTextW(window, &mut letters) };
    String::from_utf16_lossy(&letters[..count as usize])
}

#[test]
fn a_click_types_scrolls_and_lands_on_the_right_pixel() {
    let _alone = alone();
    // SAFETY: plain window calls on one thread with constant names.
    let edit = unsafe {
        let make = |class: PCWSTR, style, (x, y, w, h), parent| {
            CreateWindowExW(WS_EX_TOPMOST, class, w!(""), style, x, y, w, h, parent, None, None, None)
                .unwrap()
        };
        let window = make(w!("#32770"), WS_POPUP | WS_VISIBLE, (100, 100, 500, 300), None);
        make(w!("EDIT"), WS_CHILD | WS_VISIBLE, (20, 100, 200, 30), Some(window))
    };
    let_windows_work();
    let mut sender = Sender::new(WindowsOutlet::default());

    for (x, y) in [(7.5, 9.5), (400.5, 300.5), (799.5, 599.5)] {
        sender.carry_out(&[Action::MoveTo(Vec2::new(x, y))]);
        let_windows_work();
        assert_eq!(WindowsOutlet::default().pointer(), Some((x as i32, y as i32)));
    }

    sender.carry_out(&[
        Action::MoveTo(Vec2::new(150.0, 215.0)),
        Action::Down(PcKey::MouseLeft),
        Action::Up(PcKey::MouseLeft),
    ]);
    let_windows_work();
    sender.carry_out(&[Action::Edit(TextEdit::Type("Héllo wörld".into()))]);
    let_windows_work();
    assert_eq!(text_of(edit), "Héllo wörld");

    sender.carry_out(&[Action::Edit(TextEdit::Erase(6))]);
    let_windows_work();
    assert_eq!(text_of(edit), "Héllo");

    let arrow = |key| [Action::Down(key), Action::Up(key)];
    sender.carry_out(&[arrow(PcKey::Left), arrow(PcKey::Left)].concat());
    sender.carry_out(&[Action::Edit(TextEdit::Type("_".into()))]);
    let_windows_work();
    assert_eq!(text_of(edit), "Hél_lo");
}

#[test]
fn every_key_goes_down_and_up_as_the_key_it_is() {
    // These act wherever they are pressed: the Start menu, sound, music.
    press_all(|number| !EVERYWHERE.contains(&number));
}

#[test]
#[ignore = "mutes the PC, plays music and takes a screenshot"]
fn keys_that_act_everywhere_go_down_and_up_too() {
    press_all(|number| EVERYWHERE.contains(&number));
}

const EVERYWHERE: [i32; 10] = [0x5B, 0x2C, 0xA6, 0xA7, 0xAD, 0xAE, 0xAF, 0xB0, 0xB1, 0xB3];

fn press_all(these: impl Fn(i32) -> bool) {
    let _alone = alone();
    // The keys go to a window of this test, never to somebody's work.
    // SAFETY: plain window calls on one thread with constant names.
    let window = unsafe {
        let style = WS_POPUP | WS_VISIBLE;
        CreateWindowExW(
            WS_EX_TOPMOST,
            w!("#32770"),
            w!(""),
            style,
            100,
            100,
            500,
            300,
            None,
            None,
            None,
            None,
        )
    }
    .unwrap();
    // The numbers Windows gives to keys, from its documentation.
    let numbers = [
        1, 2, 4, 0x0D, 0x1B, 0x09, 0x10, 0x11, 0x12, 0x5B, 0x26, 0x28, 0x25, 0x27, 0x2C, 0xA6, 0xAF, 0xAE,
        0xAD, 0xB3, 0xBE, 0x48, 0x57, 0x08, 0x43, 0x44, 0x54, 0x56, 0x5A, 0x74, 0x7A, 0xB0, 0xB1, 0xA7, 0x46,
        0x21, 0x22,
    ];
    let is_down = |number: i32| {
        let_windows_work();
        // SAFETY: a plain question.
        unsafe { GetAsyncKeyState(number) < 0 }
    };
    assert_eq!(numbers.len(), PcKey::ALL.len());
    let mut sender = Sender::new(WindowsOutlet::default());
    let click = [Action::Down(PcKey::MouseLeft), Action::Up(PcKey::MouseLeft)];
    sender.carry_out(&[&[Action::MoveTo(Vec2::new(300.5, 200.5))][..], &click].concat());
    let_windows_work();
    for (key, number) in PcKey::ALL.into_iter().zip(numbers).filter(|(_, number)| these(*number)) {
        // SAFETY: a plain question.
        assert_eq!(unsafe { GetForegroundWindow() }, window, "before {key:?}");
        sender.carry_out(&[Action::Down(key)]);
        assert!(is_down(number), "{key:?}");
        sender.carry_out(&[Action::Up(key)]);
        assert!(!is_down(number), "{key:?} stayed down");
    }
    sender.carry_out(&[Action::Down(PcKey::Alt), Action::Down(PcKey::Shift), Action::Down(PcKey::MouseLeft)]);
    drop(sender);
    assert!(![0x12, 0x10, 1].into_iter().any(is_down), "the end lets go of everything");
}

#[test]
fn the_window_in_front_is_moved_and_sized_and_never_lost() {
    let _alone = alone();
    let make = |style: WINDOW_STYLE| {
        // SAFETY: plain window calls with constant names.
        unsafe {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Edit"),
                w!("Carried"),
                style | WS_VISIBLE,
                200,
                150,
                500,
                400,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let_windows_work();
            assert!(SetForegroundWindow(window).as_bool());
            let_windows_work();
            window
        }
    };
    let place = |window: HWND| {
        let_windows_work();
        let mut at = RECT::default();
        // SAFETY: the window is alive, and the answer goes to a local.
        unsafe { GetWindowRect(window, &raw mut at) }.unwrap();
        [at.left, at.top, at.right - at.left, at.bottom - at.top]
    };
    let window = make(WS_POPUP | WS_THICKFRAME);
    let mut sender = Sender::new(WindowsOutlet::default());
    let step = |by: (f32, f32), grow: (f32, f32)| Action::Window {
        by: Vec2::new(by.0, by.1),
        grow: Vec2::new(grow.0, grow.1),
    };
    // Many small steps without waiting for the window to follow.
    for _ in 0..100 {
        sender.carry_out(&[step((1.0, 0.0), (0.0, 1.0))]);
    }
    assert_eq!(place(window), [300, 150, 500, 500]);
    std::thread::sleep(Duration::from_millis(450));
    // Far too far in every way.
    sender.carry_out(&[step((9_000.0, 9_000.0), (-9_000.0, -9_000.0))]);
    let [left, top, wide, high] = place(window);
    // SAFETY: plain questions.
    let screen = unsafe { (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    assert!(left < screen.0 - 50 && top < screen.1 - 30, "it can still be reached: {left}, {top}");
    assert!(wide >= 200 && high >= 150, "{wide} by {high}");
    // SAFETY: the window is alive.
    unsafe {
        _ = ShowWindow(window, SW_MAXIMIZE);
    }
    std::thread::sleep(Duration::from_millis(450));
    let_windows_work();
    sender.carry_out(&[step((-40.0, 0.0), (0.0, 0.0))]);
    let_windows_work();
    // SAFETY: a plain question, and the end of the window.
    unsafe {
        assert!(!IsZoomed(window).as_bool(), "it leaves the edges when it is moved");
        DestroyWindow(window).unwrap();
    }
    // A window with a fixed size keeps it.
    let fixed = make(WS_POPUP);
    sender.carry_out(&[step((10.0, 10.0), (50.0, 50.0))]);
    assert_eq!(place(fixed), [210, 160, 500, 400]);
    // SAFETY: made above.
    unsafe { DestroyWindow(fixed) }.unwrap();
}
