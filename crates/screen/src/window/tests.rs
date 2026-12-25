use super::*;
use crate::{ButtonNames, Learned, Shown, Slide, Switch, WayOut};
use brain::{Layout, WHEEL};
use model::{ButtonSet, PadFamily};

pub(crate) fn facts() -> Facts {
    Facts {
        names: ButtonNames(PadFamily::DualShock4),
        pad: Shown {
            name: Some("Wireless Controller".into()),
            wireless: Some(true),
            battery: Some((72, false)),
            ..Shown::default()
        },
        on: true,
        why_off: None,
        layout: Layout::default().each().collect(),
        wheel: WHEEL,
        programs: vec!["Chrome".into(), "VLC".into()],
        program: None,
        has_own: false,
        switches: vec![Switch::LockOn, Switch::Frame, Switch::Rumble, Switch::Light, Switch::Games],
        slides: vec![
            (Slide::Pointer, 0.5, "1x".into()),
            (Slide::Reach, 0.5, "1x".into()),
            (Slide::Magnet, 0.3, "30 %".into()),
            (Slide::Scroll, 0.62, "1.45x".into()),
        ],
        learned: Learned { known: 0.62, days: vec![(40, 12), (60, 24), (52, 27), (80, 44), (64, 40)] },
        speech: "Ready. Click into some text, press Triangle and talk.".into(),
        speech_needs: None,
        speak: Some(Button::Top),
        speaking: false,
        heard: false,
        look: Look::Light,
        dark: false,
        calm: false,
        notices: Vec::new(),
        first_time: false,
        version: "Version 1.0.0",
    }
}

/// Draws until nothing moves any more.
fn settle(window: &mut Window, facts: &Facts, now_s: &mut f64) -> Vec<Want> {
    let mut wants = Vec::new();
    for _ in 0..90 {
        *now_s += 1.0 / 60.0;
        wants.extend(window.frame(*now_s, 1040, 716, facts));
    }
    wants
}

/// Pictures to look at: `cargo test -p screen pictures -- --ignored`.
#[test]
#[ignore = "writes pictures"]
fn pictures() {
    let mut window = Window::new().unwrap();
    let mut now_s = 10.0;
    let mut save = |window: &mut Window, name: &str, facts: &Facts| {
        for _ in 0..60 {
            now_s += 1.0 / 60.0;
            window.frame(now_s, 1040 * 3 / 2, 716 * 3 / 2, facts);
        }
        std::fs::write(format!("/tmp/w-{name}.png"), window.canvas().png().unwrap()).unwrap();
    };
    for (look, tag) in [(Look::Light, "light"), (Look::Dark, "dark")] {
        let mut now = Facts { look, ..facts() };
        for page in Page::ALL {
            window.go_to(page);
            now.pad.buttons = if page == Page::Home {
                [Button::Top].into_iter().fold(ButtonSet::EMPTY, |mut set, b| {
                    set.set(b, true);
                    set
                })
            } else {
                ButtonSet::EMPTY
            };
            now.pad.sticks[1] = Vec2::new(0.7, -0.5);
            save(&mut window, &format!("{tag}-{page:?}"), &now);
        }
        now.pad = facts().pad;
        for (name, sheet) in [
            ("button", Sheet::Button(Button::Top)),
            ("wheel", Sheet::Wheel(None)),
            ("ready", Sheet::ReadyMade),
            ("forget", Sheet::Forget),
        ] {
            window.go_to(Page::Home);
            window.open_sheet(sheet);
            save(&mut window, &format!("{tag}-sheet-{name}"), &now);
        }
        window.go_to(Page::Home);
        now.notices = vec![Notice {
            code: "steam",
            title: "Steam is using your controller too",
            says: "Close Steam, or switch off Steam Input for this controller.",
            way_out: Some(("Bluetooth", WayOut::Bluetooth)),
        }];
        now.pad.name = None;
        now.on = false;
        save(&mut window, &format!("{tag}-notice"), &now);
        now = Facts { look, ..facts() };
        for step in 0..9 {
            window.guide = Some(guide::Guide::at(step));
            save(&mut window, &format!("{tag}-guide-{step}"), &now);
        }
        window.guide = None;
    }
}
