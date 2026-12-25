//! Types and clicks into a real window of this test. Runs on Windows only.
#![cfg(windows)]
#![allow(unsafe_code, clippy::unwrap_used)]

use model::{Action, PcKey, TextEdit, Vec2};
use sender::{Outlet, Sender, WindowsOutlet};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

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
