use super::*;
use crate::{ButtonNames, Learned, Shown, Slide, Switch, WayOut};
use brain::{Does, Layout, WHEEL};
use model::{ButtonSet, PadFamily};
use pretend::Chance;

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
        holds: Layout::default().each_held().collect(),
        wheel: WHEEL,
        shortcuts: vec!["nothing".into(); 8],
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
        learned: Learned {
            known: 0.62,
            days: vec![(40, 12), (60, 24), (52, 27), (80, 44), (64, 40)],
            practice: (0, 0),
        },
        speech: "Ready. Click into some text, press Triangle and talk.".into(),
        speech_needs: None,
        speak_here: false,
        voice_model: crate::VoiceModel::Missing,
        speak: Some(Button::Top),
        speaking: false,
        heard: false,
        offer: Some(("This changes 3 buttons, 1 held button, 2 wheel slices, 1 shortcut.".into(), true)),
        look: Look::Light,
        dark: false,
        calm: false,
        notices: Vec::new(),
        first_time: false,
        version: "Version 1.0.0",
    }
}

/// Somebody at the window, with an app behind it that does what they want.
struct Person {
    window: Window,
    facts: Facts,
    now_s: f64,
    wants: Vec<Want>,
}

impl Person {
    fn new(facts: Facts) -> Self {
        let mut person = Self { window: Window::new().unwrap(), facts, now_s: 5.0, wants: Vec::new() };
        person.wait(1.0);
        person
    }

    fn look(&mut self) {
        self.now_s += 1.0 / 60.0;
        for want in self.window.frame(self.now_s, 1040, 716, &self.facts) {
            self.answer(want);
            self.wants.push(want);
        }
    }

    fn answer(&mut self, want: Want) {
        let facts = &mut self.facts;
        match want {
            Want::OnOff => facts.on ^= true,
            Want::Switch(switch, on) => {
                facts.switches.retain(|s| *s != switch);
                facts.switches.extend(on.then_some(switch));
            }
            Want::Slide(slide, share, _) => {
                assert!((0.0..=1.0).contains(&share), "{share}");
                for (which, at, _) in &mut facts.slides {
                    if *which == slide {
                        *at = share;
                    }
                }
            }
            Want::Button(button, does) => {
                for (which, what) in &mut facts.layout {
                    if *which == button {
                        *what = does;
                    }
                }
            }
            Want::Hold(button, does) => {
                for (which, what) in &mut facts.holds {
                    if *which == button {
                        *what = does;
                    }
                }
            }
            Want::Wheel(slice, does) => facts.wheel[slice] = does,
            Want::UsualWheel => facts.wheel = WHEEL,
            Want::Program(which) => {
                assert!(which.is_none_or(|i| i < facts.programs.len()));
                facts.program = which;
            }
            Want::Look(look) => facts.look = look,
            Want::SpeakHere(here) => facts.speak_here = here,
            Want::Download => facts.voice_model = crate::VoiceModel::Arriving(0),
            Want::StopDownload => facts.voice_model = crate::VoiceModel::Missing,
            Want::Forget => facts.learned = Learned::default(),
            Want::GuideSeen => facts.first_time = false,
            Want::PutAway(_)
            | Want::ReadyMade(_)
            | Want::CopyButtons
            | Want::PasteButtons
            | Want::UseButtons
            | Want::HoldStill
            | Want::File
            | Want::WayOut(_) => {}
        }
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds * 60.0) as usize {
            self.look();
        }
    }

    fn click(&mut self, at: Vec2) {
        for input in [Input::Over(at.x, at.y), Input::Down(at.x, at.y)] {
            self.window.take(input);
        }
        self.look();
        self.window.take(Input::Up(at.x, at.y));
        self.look();
        self.look();
    }

    /// Clicks what is there, and says what they wanted with it.
    fn click_there(&mut self, x: f32, y: f32) -> Vec<Want> {
        let places = self.window.places();
        let at = Vec2::new(x, y);
        assert!(places.iter().any(|(area, _)| area.contains(at)), "nothing to click at {x}, {y}");
        self.wants.clear();
        self.click(at);
        std::mem::take(&mut self.wants)
    }
}

#[test]
fn it_comes_to_rest_and_then_draws_nothing() {
    for page in Page::ALL {
        let mut person = Person::new(facts());
        person.window.go_to(page);
        person.wait(1.5);
        assert!(!person.window.is_moving(), "{page:?} never rests");
        person.look();
        assert!(!person.window.canvas().has_changed(), "{page:?} is drawn again for nothing");
    }
}

#[test]
fn every_switch_can_be_reached_and_goes_both_ways() {
    let mut seen = std::collections::HashSet::new();
    let mut person = Person::new(facts());
    for page in [Page::Aim, Page::Extras, Page::Settings] {
        person.window.go_to(page);
        person.wait(1.0);
        for (area, _) in person.window.places() {
            if area.min.x < SIDE {
                continue;
            }
            person.wants.clear();
            person.click(area.middle());
            let first = person.wants.clone();
            let Some(Want::Switch(switch, on)) = first.first().copied() else {
                person.window.take(Input::Escape);
                person.window.guide = None;
                person.wait(0.6);
                person.window.go_to(page);
                person.wait(0.6);
                continue;
            };
            person.wait(0.4);
            person.wants.clear();
            person.click(area.middle());
            assert_eq!(person.wants, [Want::Switch(switch, !on)], "{switch:?} does not go back");
            person.wait(0.4);
            seen.insert(switch);
        }
    }
    let missing: Vec<Switch> = [
        Switch::LockOn,
        Switch::Frame,
        Switch::NextMove,
        Switch::Swipes,
        Switch::Wheel,
        Switch::Gestures,
        Switch::Video,
        Switch::Hop,
        Switch::GlideScroll,
        Switch::FindPointer,
        Switch::Laser,
        Switch::Carry,
        Switch::LearnMouse,
        Switch::SleepLight,
        Switch::Light,
        Switch::Rumble,
        Switch::Games,
        Switch::AutoStart,
        Switch::Calm,
    ]
    .into_iter()
    .filter(|s| !seen.contains(s))
    .collect();
    assert_eq!(missing, [], "these have no switch");
}

#[test]
fn the_guide_can_be_done_by_hand_from_start_to_end() {
    let mut person = Person::new(Facts { first_time: true, ..facts() });
    assert!(person.window.guides());
    let step = |person: &Person| person.window.guide.map(|g| format!("{g:?}")).unwrap_or_default();
    // Circle is Escape, and trying it must not end the guide.
    person.window.take(Input::Escape);
    person.wait(0.3);
    assert!(step(&person).contains("Connect"), "{}", step(&person));
    person.facts.pad.sticks[1] = Vec2::new(0.6, 0.0);
    person.wait(0.1);
    person.facts.pad.sticks = Shown::default().sticks;
    person.wait(1.6);
    assert!(step(&person).contains("Steer"), "{}", step(&person));
    // Everywhere in its card, until the circle was found.
    for y in 0..40 {
        for x in 0..30 {
            person.window.take(Input::Over(540.0 + x as f32 * 16.0, 200.0 + y as f32 * 10.0));
            if y % 4 == 0 {
                person.look();
            }
        }
    }
    person.wait(1.6);
    assert!(step(&person).contains("Click"), "{}", step(&person));
    for wanted in ["Jump", "Scroll"] {
        for _ in 0..6 {
            for (area, _) in person.window.places() {
                let at = area.middle();
                if at.y < 600.0 && at.x > 500.0 && !step(&person).contains(wanted) {
                    person.click(at);
                }
            }
        }
        person.wait(1.6);
        assert!(step(&person).contains(wanted), "{}", step(&person));
    }
    for _ in 0..30 {
        person.window.take(Input::Wheel(-1.0));
        person.look();
    }
    person.wait(1.6);
    assert!(step(&person).contains("Speak"), "{}", step(&person));
    let area = person.window.text_box().expect("a place for the words");
    assert!(area.min.x > 500.0 && area.max.x < 1040.0 && area.size().y > 60.0, "{area:?}");
    person.facts.speaking = true;
    person.wait(0.5);
    person.facts.heard = true;
    person.wait(0.5);
    person.facts.speaking = false;
    person.wait(1.6);
    assert!(step(&person).contains("Pause"), "{}", step(&person));
    assert_eq!(person.window.text_box(), None);
    person.facts.on = false;
    person.wait(0.5);
    person.facts.on = true;
    person.wait(1.6);
    assert!(step(&person).contains("More"), "{}", step(&person));
    person.click_there(947.0, 658.0);
    person.wait(0.6);
    assert!(step(&person).contains("Done"), "{}", step(&person));
    assert_eq!(person.click_there(947.0, 658.0), [Want::GuideSeen]);
    person.wait(0.5);
    assert!(!person.window.guides() && person.window.page == Page::Home);
}

#[test]
fn whoever_knows_it_leaves_the_guide_at_once() {
    let mut person = Person::new(Facts { first_time: true, ..facts() });
    // Some place at the top or the foot ends it without going through it all.
    let left = person.window.places().into_iter().any(|(area, _)| {
        person.window.show_guide();
        person.wait(0.2);
        person.wants.clear();
        person.click(area.middle());
        person.wants.contains(&Want::GuideSeen)
    });
    assert!(left, "no way out of the guide");
}

#[test]
fn a_sheet_closes_by_escape_and_by_a_click_beside_it() {
    for sheet in [
        Sheet::Button(Button::Top),
        Sheet::Wheel(None),
        Sheet::Wheel(Some(3)),
        Sheet::ReadyMade,
        Sheet::Shortcuts,
        Sheet::Paste,
        Sheet::Forget,
        Sheet::Speak,
    ] {
        for by_key in [true, false] {
            let mut person = Person::new(facts());
            person.window.open_sheet(sheet);
            person.wait(0.6);
            assert!(person.window.sheet.is_some());
            if by_key {
                person.window.take(Input::Escape);
            } else {
                person.click(Vec2::new(4.0, 4.0));
            }
            person.wait(0.6);
            assert_eq!(person.window.sheet, None, "{sheet:?} stays");
        }
    }
}

#[test]
fn the_keyboard_reaches_everything() {
    for page in Page::ALL {
        let mut person = Person::new(facts());
        person.window.go_to(page);
        person.wait(1.0);
        let count = person.window.places().len();
        for key in [Input::Next, Input::Before] {
            for _ in 0..count + 2 {
                person.window.take(key);
                person.look();
            }
            person.window.take(Input::More);
            person.look();
        }
        person.window.take(Input::Press);
        person.wait(0.2);
    }
}

#[test]
fn a_trouble_shows_its_way_out_and_can_be_put_away() {
    let notice = Notice {
        code: "test",
        title: "Something",
        says: "Do this.",
        way_out: Some(("Open", WayOut::Folder)),
    };
    let mut person = Person::new(Facts { notices: vec![notice], ..facts() });
    person.window.go_to(Page::Settings);
    person.wait(1.0);
    let foot = |person: &Person| -> Vec<Vec2> {
        let places = person.window.places().into_iter().map(|(area, _)| area.middle());
        places.filter(|at| at.y > 660.0 && at.x > SIDE).collect()
    };
    let buttons = foot(&person);
    assert_eq!(buttons.len(), 2);
    for at in buttons.into_iter().rev() {
        person.click(at);
        person.wait(0.3);
    }
    assert!(person.wants.contains(&Want::WayOut(WayOut::Folder)));
    assert_eq!(foot(&person).len(), 0, "it was put away");
    person.facts.notices.clear();
    person.wait(0.1);
    person.facts.notices.push(notice);
    person.wait(0.5);
    assert_eq!(foot(&person).len(), 2, "and is back when it happens again");
}

/// Whatever somebody does, in whatever order.
#[test]
fn wild_clicking_breaks_nothing() {
    for seed in 0..4 {
        let mut chance = Chance::new(seed);
        let mut person = Person::new(Facts { first_time: seed % 2 == 0, ..facts() });
        for round in 0..600 {
            let places = person.window.places();
            let at = if chance.below(8) == 0 || places.is_empty() {
                Vec2::new(chance.unit() * 1100.0 - 30.0, chance.unit() * 760.0 - 20.0)
            } else {
                places[chance.below(places.len())].0.middle()
            };
            match chance.below(24) {
                0 => person.window.take(Input::Escape),
                1 => person.window.take(Input::Next),
                2 => person.window.take(Input::Before),
                3 => person.window.take(Input::Press),
                4 => person.window.take(Input::Less),
                5 => person.window.take(Input::More),
                6 => person.window.take(Input::Wheel(chance.unit() * 40.0 - 20.0)),
                7 => person.window.take(Input::Away),
                8 => person.window.closed(),
                9 => person.window.take(Input::Up(at.x, at.y)),
                10 => {
                    let there = facts().pad;
                    person.facts.pad = if chance.below(2) == 0 { there } else { Shown::default() };
                }
                11 => person.facts.speech_needs = (chance.below(2) == 0).then_some(WayOut::Microphone),
                12 => person.facts.calm ^= true,
                13 => person.facts.speaking ^= true,
                14 => person.facts.programs.truncate(chance.below(3)),
                15 => {
                    let much = (0..chance.below(40)).map(|i| (i as u32 * 7, i as u32 * 3)).collect();
                    person.facts.learned = Learned { known: chance.unit(), days: much, practice: (0, 0) };
                }
                _ => person.click(at),
            }
            if person.facts.program.is_some_and(|i| i >= person.facts.programs.len()) {
                person.facts.program = None;
            }
            if chance.below(60) == 0 {
                person.wait(1.0);
            }
            person.look();
            for (area, _) in person.window.places() {
                let inside =
                    area.min.x >= -1.0 && area.max.x <= 1041.0 && area.min.y >= -1.0 && area.max.y <= 717.0;
                assert!(inside, "round {round}: {area:?} is outside the window");
            }
        }
        person.window.closed();
        person.window.guide = None;
        person.facts.first_time = false;
        person.wait(2.0);
        assert!(!person.window.is_moving(), "seed {seed} never rests");
    }
}

#[test]
fn it_can_have_any_size() {
    let mut window = Window::new().unwrap();
    for (width, height) in [(0, 0), (1, 1), (3, 900), (900, 3), (1040, 716), (2_600, 1_790), (400, 300)] {
        for _ in 0..3 {
            window.frame(1.0, width, height, &facts());
        }
        assert_eq!(window.canvas().size(), (width.max(1), height.max(1)));
    }
}

/// How long pictures take: `cargo test -p screen --release speed -- --ignored --nocapture`.
#[test]
#[ignore = "takes the time"]
fn speed() {
    for (zoom, name) in [(1.0_f32, "1040 by 716"), (1.5, "1560 by 1074"), (2.0, "2080 by 1432")] {
        let (width, height) = ((WINDOW.0 * zoom) as u32, (WINDOW.1 * zoom) as u32);
        let mut window = Window::new().unwrap();
        let mut now_s = 1.0;
        let mut took = Vec::new();
        for round in 0..20 {
            window.go_to(Page::ALL[round % 5]);
            for _ in 0..40 {
                now_s += 1.0 / 60.0;
                let began = std::time::Instant::now();
                window.frame(now_s, width, height, &facts());
                took.push(began.elapsed().as_secs_f64() * 1_000.0);
            }
        }
        took.sort_by(f64::total_cmp);
        let at = |share: f64| took[(took.len() as f64 * share) as usize];
        println!(
            "{name}: half under {:.1} ms, 95 of 100 under {:.1}, worst {:.1}",
            at(0.5),
            at(0.95),
            at(0.999)
        );
    }
}

/// What a controller in use costs while the window is open.
#[test]
#[ignore = "takes the time"]
fn speed_with_a_live_stick() {
    let mut window = Window::new().unwrap();
    let mut now = facts();
    let mut took = Vec::new();
    for i in 0..400 {
        let turn = i as f32 / 9.0;
        now.pad.sticks[1] = Vec2::new(turn.cos(), turn.sin()) * 0.5;
        let began = std::time::Instant::now();
        window.frame(1.0 + f64::from(i) / 60.0, 1040, 716, &now);
        took.push(began.elapsed().as_secs_f64() * 1_000.0);
    }
    took.sort_by(f64::total_cmp);
    println!("a live stick: half under {:.2} ms, 95 of 100 under {:.2}", took[200], took[380]);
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
        let file = std::env::temp_dir().join(format!("w-{name}.png"));
        std::fs::write(file, window.canvas().png().unwrap()).unwrap();
    };
    for (look, tag) in [(Look::Light, "light"), (Look::Dark, "dark")] {
        let mut now = Facts { look, ..facts() };
        // Second jobs and shortcuts, to see that the longest words fit.
        now.holds[3].1 = Does::ClipboardHistory;
        now.holds[5].1 = Does::VideoFullScreen;
        now.shortcuts[0] = "Ctrl+Shift+T".into();
        now.shortcuts[1] = "open https://example.com/a/very/long/address/that/goes/on/and/on".into();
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
            ("shortcuts", Sheet::Shortcuts),
            ("paste", Sheet::Paste),
            ("forget", Sheet::Forget),
            ("speak", Sheet::Speak),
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
