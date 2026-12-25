//! The words on each page.

use brain::Method;
use model::{Button, Link, PadInfo};
use screen::{ButtonNames, Message};
use trial::Verdict;

pub(super) fn connect(notice: Option<&str>) -> Message {
    let mut lines = vec![
        "Plug it in with a USB cable, or pair it in Windows Settings under Bluetooth & devices.".to_owned(),
        "To pair a DualShock 4, hold Share and the PS button until the light bar flashes quickly.".to_owned(),
        "If it is connected and this page stays, close Steam and DS4Windows. They can hide the controller."
            .to_owned(),
    ];
    lines.extend(notice.map(str::to_owned));
    Message {
        title: "Connect your controller".into(),
        lines,
        hint: "This page goes on by itself".into(),
        progress: None,
    }
}

pub(super) fn hold_still(again: bool, done: f32, names: ButtonNames) -> Message {
    let first = if again {
        "It moved, so this starts again. Leave it on the table for two seconds."
    } else {
        "Leave it on a table for two seconds. This teaches the tilt sensor what \"still\" is, so the \
         pointer does not creep."
    };
    Message {
        title: "Put the controller down".into(),
        lines: vec![first.into()],
        hint: format!("{}: skip", names.of(Button::Right)),
        progress: Some(done),
    }
}

pub(super) const fn in_short(way: Method) -> &'static str {
    match way {
        Method::GyroSwipe => "Tilt to aim, hold and sweep through a whole word",
        Method::GyroPress => "Tilt to aim, press for each letter",
        Method::TouchpadSwipe => "Slide one finger over the touchpad through a whole word",
        Method::TwoSticks => "Each stick picks letters on its own half",
        Method::KeyByKey => "Hop with the D-pad, as Windows' own controller keyboard does",
    }
}

pub(super) const fn missing(way: Method) -> &'static str {
    match way {
        Method::GyroSwipe | Method::GyroPress => "This controller has no tilt sensor",
        Method::TouchpadSwipe => "This controller has no touchpad",
        Method::TwoSticks | Method::KeyByKey => "This controller can't do this",
    }
}

pub(super) fn intro(way: Method, left_after: Option<usize>, n: ButtonNames) -> Message {
    let (press, freeze) = (n.right_trigger(), n.left_trigger());
    let (cross, square) = (n.of(Button::Bottom), n.of(Button::Left));
    let recenter = n.of(Button::RightStick);
    let picks =
        format!("Left, Up and Right on the D-pad pick a word above the keys. {square} removes a wrong one.");
    let hands = format!(
        "Hold {freeze} to freeze the pointer while you move your hands back. {recenter} puts it in the middle."
    );
    let mut lines = match way {
        Method::GyroSwipe => vec![
            "Tilt the controller to move the pointer over the keys.".to_owned(),
            format!("Hold {press} on the first letter, sweep through the others and let go. The word types itself, with its space."),
            format!("For a single letter, press {press} or {cross} without sweeping."),
            picks,
            hands,
        ],
        Method::GyroPress => vec![
            "Tilt the controller to move the pointer over the keys.".to_owned(),
            format!("Press {press} or {cross} for each letter."),
            picks,
            hands,
        ],
        Method::TouchpadSwipe => vec![
            "The touchpad is the whole keyboard: its left edge is Q, A and Z, its right edge is P.".to_owned(),
            "Put a finger down on the first letter, slide through the others and lift. The word types itself, with its space.".to_owned(),
            format!("For a single letter, rest a finger on it and press the touchpad or {press}."),
            picks,
        ],
        Method::TwoSticks => vec![
            format!("The left stick picks a letter on the left half, and {freeze} types it."),
            format!("The right stick picks a letter on the right half, and {press} types it."),
            "Push a stick and hold it there while you press. Let go and it rests on D or K.".to_owned(),
            picks,
        ],
        Method::KeyByKey => vec![
            "Move from key to key with the D-pad or the left stick.".to_owned(),
            format!("Press {cross} or {press} for each letter."),
            "There are no word guesses here. This is the slow way that the others have to beat.".to_owned(),
        ],
    };
    lines.push(format!(
        "{} is space. {} goes to the next phrase. Type fast, and fix mistakes only when you notice them.",
        n.of(Button::Top),
        n.of(Button::Options)
    ));
    let title = match left_after {
        Some(0) => format!("{} (last one today)", trial::name(way)),
        Some(left) => format!("{} ({left} more after this)", trial::name(way)),
        None => trial::name(way).to_owned(),
    };
    Message {
        title,
        lines,
        hint: format!("{cross}: start with two warm-up phrases     {}: back", n.of(Button::Right)),
        progress: None,
    }
}

pub(super) fn paused(lost: bool, n: ButtonNames) -> Message {
    Message {
        title: if lost { "Controller lost" } else { "Paused" }.into(),
        lines: vec![if lost {
            "Reconnect it to go on. Nothing you finished is lost.".into()
        } else {
            "The phrase you were on starts again as a new one.".into()
        }],
        hint: format!("{}: go on     {}: leave this round", n.of(Button::Bottom), n.of(Button::Right)),
        progress: None,
    }
}

pub(super) fn about_pad(pad: &PadInfo) -> String {
    let link = match pad.link {
        Link::Cable => " by cable",
        Link::Wireless => " by Bluetooth",
        Link::Unknown => "",
    };
    format!("{}{link}", pad.name)
}

pub(super) fn verdict(verdict: Verdict, empty: bool) -> String {
    let days = |n: u32| if n == 1 { "1 more day".to_owned() } else { format!("{n} more days") };
    match verdict {
        Verdict::TooEarly { .. } if empty => {
            "No rounds yet. Try one way for a minute, or start today's test.".into()
        }
        Verdict::TooEarly { days_left: 0, .. } => {
            "Type one round key by key as well, so there is something to compare with.".into()
        }
        Verdict::TooEarly { days_left, needs_yardstick } => {
            let more = if needs_yardstick { ", with at least one round key by key" } else { "" };
            format!("Too early to judge: {} to go{more}. Speed usually climbs every day.", days(days_left))
        }
        Verdict::Passed(way) => format!(
            "{} passes: fast enough, accurate enough, and well ahead of hopping key by key.",
            trial::name(way)
        ),
        Verdict::Failed(way) => format!(
            "Nothing passes yet. {} came closest. The goal is 20 words a minute with at most 2 letters in 100 \
             wrong, and one and a half times the speed of key by key.",
            trial::name(way)
        ),
    }
}
