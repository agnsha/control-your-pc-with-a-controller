//! Whole sessions, from controller readings to scores, with a pretend player,
//! the real word guesser and no window.

use super::*;
use keys::Key;
use model::{Link, PadAbilities, PadFamily};
use pretend::{Chance, Hand, PadScript};
use screen::TypingPage;
use words::Guesser;

const PAD: PadId = PadId(1);

struct Player {
    flow: Flow,
    script: PadScript,
    guesser: Guesser,
    effects: Vec<Effect>,
    now_us: u64,
    /// Everything the pad sent, to play in the real app.
    sent: Vec<Entry>,
}

fn pad(family: PadFamily) -> PadInfo {
    let sony = family == PadFamily::DualShock4;
    PadInfo {
        id: PAD,
        name: "Pretend pad".into(),
        family,
        abilities: PadAbilities {
            gyro: sony,
            accelerometer: sony,
            touchpad: sony,
            ..PadAbilities::default()
        },
        link: Link::Wireless,
    }
}

impl Player {
    fn with(family: PadFamily) -> Self {
        let mut player = Self {
            flow: Flow::new(Settings::default(), Vec::new(), "2026-12-25".into(), "Documents".into(), 7),
            script: PadScript::new(),
            guesser: Guesser::english().unwrap(),
            effects: Vec::new(),
            now_us: 1_000_000,
            sent: Vec::new(),
        };
        player.input(Input::Pad(PadEvent::Connected(pad(family))));
        // Buttons held at the first reading don't count as pressed.
        player.play(|s| s.wait_ms(8));
        player
    }

    /// Sends one input and answers any question the way the app does.
    fn input(&mut self, input: Input) {
        let mut waiting = vec![input];
        while let Some(input) = waiting.pop() {
            for effect in self.flow.step(input, self.now_us) {
                if let Effect::Ask(request) = &effect {
                    waiting.push(Input::Guess(self.guesser.answer(request)));
                } else {
                    self.effects.push(effect);
                }
            }
        }
    }

    fn play(&mut self, write: impl FnOnce(&mut PadScript) -> &mut PadScript) -> &mut Self {
        write(&mut self.script);
        for record in self.script.take() {
            self.now_us = record.time_us;
            self.sent.push(Entry::Reading(record));
            self.input(Input::Pad(PadEvent::Record(record)));
        }
        self
    }

    fn tap(&mut self, button: Button) -> &mut Self {
        self.play(|s| s.tap(button))
    }

    fn choose(&mut self, wanted: Item) -> &mut Self {
        while MENU[self.flow.focus] != wanted {
            self.tap(Button::Down);
        }
        self.tap(Button::Bottom)
    }

    fn typing(&self) -> TypingPage {
        let Scene::Typing(page) = self.flow.scene(self.now_us) else {
            panic!("not typing but on {}", self.title())
        };
        *page
    }

    fn title(&self) -> String {
        match self.flow.scene(self.now_us) {
            Scene::Message(m) => m.title,
            Scene::Menu(m) => m.title,
            Scene::Typing(p) => p.way,
            Scene::Score(s) => s.title,
            Scene::Table(t) => t.title,
        }
    }

    fn degrees(keys: Vec2) -> Vec2 {
        keys * typing::DEGREES_PER_KEY[typing::DEFAULT_AIM_SPEED]
    }

    /// Swipes the phrase on show word by word, fixing a wrong first guess.
    fn swipe_phrase(&mut self, chance: &mut Chance) {
        let phrase = self.typing().wanted;
        for word in phrase.split(' ') {
            let path = pretend::swipe(word, Hand::CAREFUL, chance);
            let from = self.typing().view.pointer.unwrap();
            self.play(|s| s.aim_by(Self::degrees(path[0] - from), 250).wait_ms(60));
            if path.len() < 30 {
                self.play(|s| s.pull_right().release_right());
            } else {
                let turns: Vec<Vec2> = path.iter().map(|p| Self::degrees(*p)).collect();
                self.play(|s| s.pull_right().wait_ms(50).aim_along(&turns).wait_ms(60).release_right());
            }
            let typed =
                |player: &Self| player.typing().typed.split(' ').next_back().unwrap_or("").to_lowercase();
            for button in [Button::DpadLeft, Button::DpadRight] {
                if typed(self) != word {
                    self.tap(button);
                }
            }
        }
        self.tap(Button::Options);
    }

    fn saved(&self) -> Vec<&Row> {
        self.effects.iter().filter_map(|e| if let Effect::Save(row) = e { Some(row) } else { None }).collect()
    }
}

#[test]
fn it_waits_for_a_controller_then_measures_drift_then_shows_the_menu() {
    let mut player = Player::with(PadFamily::DualShock4);
    assert_eq!(player.title(), "Put the controller down");
    player.play(|s| s.wait_ms(1_700));
    assert_eq!(player.title(), "Controller typing test");
    player.input(Input::Pad(PadEvent::Lost(PAD)));
    assert_eq!(player.title(), "Connect your controller");
}

#[test]
fn moving_while_it_measures_starts_the_measuring_again() {
    let mut player = Player::with(PadFamily::DualShock4);
    player.play(|s| s.aim_by(Vec2::new(30.0, 0.0), 300).wait_ms(1_300));
    assert_eq!(player.title(), "Put the controller down");
    player.play(|s| s.wait_ms(1_700));
    assert_eq!(player.title(), "Controller typing test");
}

#[test]
fn a_whole_swiped_minute_ends_in_a_believable_score() {
    let mut player = Player::with(PadFamily::DualShock4);
    player.play(|s| s.wait_ms(1_700)).choose(Item::Try(Method::GyroSwipe)).tap(Button::Bottom);
    let mut chance = Chance::new(11);
    let mut phrases = 0;
    while matches!(player.flow.page, Page::Typing(_)) {
        player.swipe_phrase(&mut chance);
        phrases += 1;
        assert!(phrases < 60, "the round never ends");
    }
    assert_eq!(player.title(), "Tilt and swipe");
    player.tap(Button::Bottom);
    assert_eq!(player.title(), "Controller typing test");
    let saved = player.saved();
    assert_eq!(saved.len(), 1);
    let row = saved[0];
    println!("pretend player: {row:?}");
    assert_eq!(row.phrases, phrases - 2, "warm-up phrases don't count");
    assert!(row.seconds >= 60.0);
    assert!((15.0..80.0).contains(&row.words_per_minute), "{}", row.words_per_minute);
    assert!(row.left_wrong < 4.0, "{}", row.left_wrong);
    assert_eq!(row.tiredness, None);
}

#[test]
fn ninety_nine_of_a_hundred_readings_take_under_two_milliseconds() {
    let mut player = Player::with(PadFamily::DualShock4);
    player.play(|s| s.wait_ms(1_700)).choose(Item::Try(Method::GyroSwipe)).tap(Button::Bottom);
    let mut chance = Chance::new(3);
    (0..4).for_each(|_| player.swipe_phrase(&mut chance));
    // The same readings again, now only the part between pad and screen.
    let mut flow = Flow::new(Settings::default(), Vec::new(), "2026-12-25".into(), "Documents".into(), 7);
    flow.step(Input::Pad(PadEvent::Connected(pad(PadFamily::DualShock4))), 0);
    let mut took: Vec<std::time::Duration> = Vec::new();
    for entry in &player.sent {
        let Entry::Reading(record) = entry else { continue };
        let started = std::time::Instant::now();
        flow.step(Input::Pad(PadEvent::Record(*record)), record.time_us);
        took.push(started.elapsed());
    }
    took.sort_unstable();
    let slow = took[took.len() * 99 / 100];
    println!("{} readings, the 99th of 100 took {slow:?}", took.len());
    assert!(slow.as_micros() < 2_000, "{slow:?}");
}

/// Not a check: writes a session that the finished app can play with `--play`.
/// `PLAY_FILE=demo.txt cargo test -p typing-test save_a_session -- --ignored`
#[test]
#[ignore = "only for making a recording"]
fn save_a_session() {
    let mut player = Player::with(PadFamily::DualShock4);
    player.play(|s| s.wait_ms(2_500)).choose(Item::Try(Method::GyroSwipe)).play(|s| s.wait_ms(1_500));
    player.tap(Button::Bottom).play(|s| s.wait_ms(800));
    let mut chance = Chance::new(11);
    while matches!(player.flow.page, Page::Typing(_)) {
        player.swipe_phrase(&mut chance);
    }
    player.play(|s| s.wait_ms(3_000)).tap(Button::Bottom).play(|s| s.wait_ms(2_000));
    std::fs::write(std::env::var_os("PLAY_FILE").unwrap(), recorder::write(&player.sent)).unwrap();
}

/// Types the phrase on show with two sticks.
fn stick_phrase(player: &mut Player) {
    let phrase = player.typing().wanted;
    for c in phrase.chars() {
        let Some(key) = Key::for_char(c) else {
            player.tap(Button::Top);
            continue;
        };
        let off = key.on_grid() - keys::home(key.half()).on_grid();
        let push = Vec2::new(off.x / 2.0, off.y) * 0.8;
        if key.half() == keys::Half::Left {
            player.play(|s| s.sticks(push, Vec2::ZERO).wait_ms(60).pull_left().release_left());
        } else {
            player.play(|s| s.sticks(Vec2::ZERO, push).wait_ms(60).pull_right().release_right());
        }
    }
    assert_eq!(player.typing().typed, phrase);
    player.tap(Button::Options);
}

#[test]
fn todays_test_on_an_xbox_pad_runs_every_way_it_can_and_asks_about_the_wrist() {
    let mut player = Player::with(PadFamily::Xbox);
    assert_eq!(player.title(), "Controller typing test", "no gyro, so nothing to measure");
    player.choose(Item::Today);
    let mut seen = Vec::new();
    for _ in 0..2 {
        let Page::Intro { way, .. } = &player.flow.page else { panic!("on {}", player.title()) };
        seen.push(*way);
        player.tap(Button::Bottom);
        while let Page::Typing(round) = &player.flow.page {
            if round.way() == Method::TwoSticks {
                stick_phrase(&mut player);
            } else {
                // Any letter will do; the clock is what matters here.
                player
                    .tap(Button::Bottom)
                    .play(|s| s.wait_ms(20_000))
                    .tap(Button::Bottom)
                    .tap(Button::Options);
            }
        }
        player.tap(Button::DpadRight).tap(Button::DpadRight).tap(Button::Bottom);
    }
    assert!(seen.contains(&Method::TwoSticks) && seen.contains(&Method::KeyByKey));
    assert_eq!(player.title(), "Scores for person 1");
    let saved = player.saved();
    assert_eq!(saved.len(), 2);
    assert!(saved.iter().all(|r| r.tiredness == Some(3) && r.day == 1));
    let sticks = saved.iter().find(|r| r.way == Method::TwoSticks).unwrap();
    assert_eq!(sticks.left_wrong, 0.0);
    // Everything is done, so choosing it again only shows the scores.
    player.tap(Button::Right);
    player.choose(Item::Today);
    assert_eq!(player.title(), "Scores for person 1");
}

#[test]
fn losing_the_controller_pauses_the_round_and_the_phrase_starts_again() {
    let mut player = Player::with(PadFamily::Xbox);
    player.choose(Item::Try(Method::TwoSticks)).tap(Button::Bottom).tap(Button::Bottom);
    let before = player.typing();
    assert_eq!(before.typed, "k");
    player.input(Input::Pad(PadEvent::Lost(PAD)));
    assert_eq!(player.title(), "Controller lost");
    player.input(Input::Go(Go::Ok));
    assert_eq!(player.title(), "Controller lost", "can't go on without a controller");
    player.input(Input::Pad(PadEvent::Connected(pad(PadFamily::Xbox))));
    assert_eq!(player.title(), "Paused");
    player.play(|s| s.wait_ms(8)).tap(Button::Bottom);
    let after = player.typing();
    assert_eq!(after.typed, "");
    assert_ne!(after.wanted, before.wanted);
}

#[test]
fn leaving_a_paused_round_saves_nothing() {
    let mut player = Player::with(PadFamily::Xbox);
    player.choose(Item::Try(Method::TwoSticks)).tap(Button::Bottom).tap(Button::Right).tap(Button::Right);
    assert_eq!(player.title(), "Controller typing test");
    assert!(player.saved().is_empty());
}

#[test]
fn ways_the_controller_lacks_say_why() {
    let mut player = Player::with(PadFamily::Xbox);
    player.choose(Item::Try(Method::GyroSwipe));
    let Scene::Menu(menu) = player.flow.scene(0) else { panic!("left the menu") };
    assert_eq!(menu.notice.as_deref(), Some("This controller has no tilt sensor"));
}

#[test]
fn settings_change_with_left_and_right_and_are_kept() {
    let mut player = Player::with(PadFamily::Xbox);
    player.flow.focus = MENU.iter().position(|i| *i == Item::AimSpeed).unwrap();
    for _ in 0..9 {
        player.tap(Button::DpadRight);
    }
    assert_eq!(player.flow.settings.aim_speed, 4, "stops at the fastest");
    assert_eq!(player.effects.last(), Some(&Effect::KeepSettings(player.flow.settings)));
}

#[test]
fn the_pcs_keyboard_and_mouse_can_move_through_the_pages_too() {
    let mut player = Player::with(PadFamily::Xbox);
    player.input(Input::Click(MENU.iter().position(|i| *i == Item::Scores).unwrap()));
    assert_eq!(player.title(), "Scores for person 1");
    player.input(Input::Go(Go::Back));
    player.input(Input::Go(Go::Up));
    assert_eq!(player.flow.focus, 0);
    player.input(Input::Click(999));
    assert_eq!(player.title(), "Controller typing test");
}

#[test]
fn movements_are_recorded_only_when_switched_on() {
    let readings = |player: &Player| {
        player.effects.iter().filter(|e| matches!(e, Effect::Record(Entry::Reading(_)))).count()
    };
    let mut player = Player::with(PadFamily::Xbox);
    player.choose(Item::Try(Method::TwoSticks)).tap(Button::Bottom).play(|s| s.wait_ms(100));
    assert_eq!(readings(&player), 0);
    player.tap(Button::Right).tap(Button::Right);
    player.flow.settings.save_movements = true;
    player.choose(Item::Try(Method::TwoSticks)).tap(Button::Bottom).play(|s| s.wait_ms(100));
    assert!(readings(&player) > 20);
    assert!(player.effects.contains(&Effect::StartRecording));
}

#[test]
fn a_controller_picked_up_in_the_menu_takes_over() {
    let mut player = Player::with(PadFamily::Xbox);
    let second = PadInfo { id: PadId(2), ..pad(PadFamily::DualShock4) };
    player.input(Input::Pad(PadEvent::Connected(second)));
    assert_eq!(player.flow.active, Some(PAD));
    let mut pressed = PadRecord::at_rest(PadId(2), 5_000_000);
    pressed.buttons.set(Button::Bottom, true);
    player.input(Input::Pad(PadEvent::Record(pressed)));
    assert_eq!(player.flow.active, Some(PadId(2)));
    assert_eq!(player.title(), "Put the controller down");
}

/// Every page, drawn at three sizes: nothing may crash, and with
/// `SAVE_PAGES` set to a folder the pictures are kept to look at.
#[test]
fn every_page_can_be_drawn() {
    let mut painter = screen::Painter::new().unwrap();
    let mut shots = Vec::new();
    let mut player = Player::with(PadFamily::DualShock4);
    player.play(|s| s.wait_ms(800));
    shots.push(("still", player.flow.scene(player.now_us)));
    player.play(|s| s.wait_ms(900));
    shots.push(("menu", player.flow.scene(player.now_us)));
    player.choose(Item::Try(Method::GyroSwipe));
    shots.push(("intro", player.flow.scene(player.now_us)));
    player.tap(Button::Bottom);
    let mut chance = Chance::new(4);
    player.swipe_phrase(&mut chance);
    let word = player.typing().wanted.split(' ').next().unwrap().to_owned();
    let path = pretend::swipe(&word, Hand::NORMAL, &mut chance);
    let from = player.typing().view.pointer.unwrap();
    let turns: Vec<Vec2> = path.iter().map(|p| Player::degrees(*p)).collect();
    player
        .play(|s| s.aim_by(Player::degrees(path[0] - from), 200).pull_right().wait_ms(50).aim_along(&turns));
    shots.push(("swiping", player.flow.scene(player.now_us)));
    player.play(|s| s.release_right());
    shots.push(("swiped", player.flow.scene(player.now_us)));
    player.tap(Button::Right);
    shots.push(("paused", player.flow.scene(player.now_us)));
    let round = Tally { phrases: 9, seconds: 154.0, letters: 280, compared: 280, wrong: 4, erased: 13 };
    let row = Row::new("2026-12-25", 1, 1, Method::GyroSwipe, &round, "Pad");
    player.flow.page = Page::Done { row: row.clone(), rate: Some(2), run: Run::Daily(vec![]) };
    shots.push(("score", player.flow.scene(0)));
    for (way, speed) in [(Method::TwoSticks, 9.0), (Method::KeyByKey, 6.2), (Method::GyroSwipe, 23.0)] {
        player.flow.rows.push(Row { way, words_per_minute: speed, day: 2, ..row.clone() });
    }
    player.flow.page = Page::Table;
    shots.push(("scores", player.flow.scene(0)));
    player.input(Input::Pad(PadEvent::Lost(PAD)));
    player.flow.page = Page::Menu;
    shots.push(("connect", player.flow.scene(0)));

    let mut xbox = Player::with(PadFamily::Xbox);
    xbox.choose(Item::Try(Method::TwoSticks)).tap(Button::Bottom);
    xbox.play(|s| s.sticks(Vec2::new(-0.9, 0.0), Vec2::new(0.6, -0.6)));
    shots.push(("sticks", xbox.flow.scene(xbox.now_us)));

    let folder = std::env::var_os("SAVE_PAGES").map(std::path::PathBuf::from);
    for (name, scene) in &shots {
        for (width, height) in [(1200, 760), (1920, 1080), (640, 480), (1, 1)] {
            painter.draw(scene, width, height);
            let mut pixels = vec![0; (width * height) as usize];
            painter.canvas().copy_to(&mut pixels);
            if width == 1200 {
                assert!(pixels.iter().any(|p| *p != pixels[0]), "{name} is empty");
                if let Some(folder) = &folder {
                    std::fs::write(folder.join(format!("{name}.png")), painter.canvas().png().unwrap())
                        .unwrap();
                }
            }
        }
    }
}
