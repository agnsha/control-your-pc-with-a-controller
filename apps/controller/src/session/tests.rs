use super::*;
use model::{Button, Link, PadAbilities, PadFamily, Target, TargetKind};
use pretend::{Chance, Hand, PadScript, swipe};
use recorder::Entry;
use sender::Stroke;
use std::cell::RefCell;
use std::rc::Rc;
use targets::{Finder, Look};

/// A desktop in memory, with one text box.
#[derive(Default)]
struct Screen {
    pointer: (i32, i32),
    text: Vec<u16>,
    keys: Vec<PcKey>,
    down: BTreeSet<PcKey>,
}

#[derive(Clone, Default)]
struct Pretend(Rc<RefCell<Screen>>);

impl Outlet for Pretend {
    fn send(&mut self, strokes: &[Stroke]) -> usize {
        let mut screen = self.0.borrow_mut();
        for stroke in strokes {
            match *stroke {
                Stroke::MoveTo(x, y) => screen.pointer = (x.clamp(0, 1919), y.clamp(0, 1079)),
                Stroke::Letter(unit, true) => screen.text.push(unit),
                Stroke::Backspace(true) => drop(screen.text.pop()),
                Stroke::Key(key, true) => {
                    screen.keys.push(key);
                    screen.down.insert(key);
                }
                Stroke::Key(key, false) => drop(screen.down.remove(&key)),
                Stroke::Letter(_, false) | Stroke::Backspace(false) => {}
                Stroke::Wheel(_) | Stroke::WheelSideways(_) => {}
            }
        }
        strokes.len()
    }
    fn carry_window(&mut self, _: (i32, i32), _: (i32, i32)) {}
    fn pointer(&self) -> Option<(i32, i32)> {
        Some(self.0.borrow().pointer)
    }
}

struct OneButton;

const BUTTON: Area = Area::new(900.0, 500.0, 1000.0, 540.0);

impl Look for OneButton {
    fn look(&mut self, _: Area) -> Vec<Target> {
        vec![Target::new(BUTTON, TargetKind::Click)]
    }
}

struct Rig {
    session: Session<Pretend>,
    screen: Pretend,
    script: PadScript,
    finder: Finder,
    wishes: Vec<Wish>,
    /// Every reading that was played.
    played: Vec<Entry>,
    now_us: u64,
}

fn info(id: u32, name: &str) -> PadInfo {
    PadInfo {
        id: PadId(id),
        name: name.into(),
        family: PadFamily::DualShock4,
        abilities: PadAbilities {
            gyro: true,
            accelerometer: true,
            touchpad: true,
            light: true,
            rumble: true,
            trigger_rumble: false,
        },
        link: Link::Wireless,
    }
}

impl Rig {
    fn new(settings: Settings) -> Self {
        let screen = Pretend::default();
        screen.0.borrow_mut().pointer = (400, 520);
        let finder = Finder::start(|| Some(OneButton)).unwrap();
        let area = Area::new(0.0, 0.0, 1920.0, 1080.0);
        let place = Place { all: area, free: area, zoom: 1.0, next: area };
        let board = Arc::clone(finder.board());
        let session = Session::new(screen.clone(), settings, board, move |_| Some(place));
        let mut rig = Self {
            session,
            screen,
            script: PadScript::new(),
            finder,
            wishes: Vec::new(),
            played: Vec::new(),
            now_us: 0,
        };
        rig.play(|s| s.wait_ms(4));
        rig
    }

    /// With the app's own keyboard on the top button.
    fn with_pad() -> Self {
        let mut settings = Settings::default();
        settings.brain.layout.set(Button::Top, Does::Keyboard);
        Self::with_pad_and(settings)
    }

    fn with_pad_and(settings: Settings) -> Self {
        let mut rig = Self::new(settings);
        // The pretend pad is number 0 or 1, whichever its readings carry.
        let id = rig.script.wait_ms(4).take()[0].pad;
        rig.tell(Told::Pad(PadEvent::Connected(PadInfo { id, ..info(0, "Pretend") })));
        rig.play(|s| s.wait_ms(8));
        rig
    }

    fn tell(&mut self, told: Told) -> &mut Self {
        let wishes = self.session.take(told, self.now_us);
        self.wishes.extend(wishes);
        self
    }

    fn play(&mut self, write: impl FnOnce(&mut PadScript) -> &mut PadScript) -> &mut Self {
        write(&mut self.script);
        for record in self.script.take() {
            self.now_us = record.time_us;
            self.played.push(Entry::Reading(record));
            self.tell(Told::Pad(PadEvent::Record(record)));
            self.session.look_around(record.time_us);
        }
        self
    }

    /// Swipes a word by tilting, from wherever the pointer is.
    fn swipe(&mut self, word: &str, chance: &mut Chance) {
        let degrees = model::tuning::typing::DEGREES_PER_KEY[model::tuning::typing::DEFAULT_AIM_SPEED];
        let path: Vec<Vec2> = swipe(word, Hand::CAREFUL, chance).iter().map(|p| *p * degrees).collect();
        let from = self.show().keyboard.unwrap().pointer.unwrap() * degrees;
        self.play(|s| {
            s.wait_ms(200)
                .aim_by(path[0] - from, 250)
                .wait_ms(120)
                .pull_right()
                .aim_along(&path)
                .wait_ms(60)
                .release_right()
        });
        // The guesser would have answered by now.
        self.play(|s| s.wait_ms(200));
    }

    fn show(&mut self) -> Show {
        self.session.show(self.now_us)
    }

    fn sign(&mut self) -> String {
        self.show().sign.map(|(text, _)| text).unwrap_or_default()
    }

    fn text(&self) -> String {
        String::from_utf16_lossy(&self.screen.0.borrow().text)
    }
}

#[test]
fn a_flick_and_a_press_click_the_button_that_was_found() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.sticks(Vec2::ZERO, Vec2::new(0.0, 0.0)).tap(Button::DpadLeft).wait_ms(400));
    let found = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        !rig.finder.board().targets().is_empty()
    });
    assert!(found, "nobody looked at the screen");
    rig.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(120));
    assert_eq!(rig.screen.0.borrow().pointer, (950, 520));
    rig.play(|s| s.tap(Button::Bottom));
    assert_eq!(rig.screen.0.borrow().keys.last(), Some(&PcKey::MouseLeft));
}

#[test]
fn scrolling_forgets_the_buttons_because_they_have_moved() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.tap(Button::DpadLeft).wait_ms(400));
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(!rig.finder.board().targets().is_empty());
    rig.play(|s| s.sticks(Vec2::new(0.0, 1.0), Vec2::ZERO).wait_ms(40));
    assert!(rig.finder.board().targets().is_empty());
}

#[test]
fn typing_reaches_the_text_box_and_asks_for_guesses() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.tap(Button::Top).tap(Button::Bottom).tap(Button::Top));
    assert_eq!(rig.text().chars().count(), 2, "{:?}", rig.text());
    assert!(rig.wishes.iter().any(|w| matches!(w, Wish::Ask(_))));
    let show = rig.show();
    assert!(show.keyboard.is_some());
    assert!(!show.at_top, "the pointer is in the upper half, so the keyboard goes below");
    rig.play(|s| s.tap(Button::Right));
    assert_eq!(rig.show().keyboard, None);
}

#[test]
fn the_keyboard_goes_up_when_the_text_is_further_down() {
    let mut rig = Rig::with_pad();
    rig.screen.0.borrow_mut().pointer = (400, 900);
    rig.play(|s| s.tap(Button::Top));
    assert!(rig.show().at_top);
}

#[test]
fn losing_the_controller_in_a_drag_lets_go_and_says_so() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.pull_right());
    assert_eq!(rig.session.held().len(), 1);
    let id = *rig.session.pads.keys().next().unwrap();
    rig.tell(Told::Pad(PadEvent::Lost(id)));
    assert!(rig.session.held().is_empty() && rig.screen.0.borrow().down.is_empty());
    assert!(rig.sign().contains("gone"), "{}", rig.sign());
    assert_eq!(rig.show().pad, "No controller");
}

#[test]
fn another_controller_takes_over_only_when_it_asks() {
    let mut rig = Rig::with_pad();
    let mut other = PadScript::new();
    let mut second = |rig: &mut Rig, write: fn(&mut PadScript) -> &mut PadScript| {
        write(&mut other);
        for record in other.take() {
            rig.tell(Told::Pad(PadEvent::Record(PadRecord { pad: PadId(77), ..record })));
        }
    };
    rig.tell(Told::Pad(PadEvent::Connected(info(77, "Second"))));
    assert!(rig.sign().contains("Second is here too"), "{}", rig.sign());
    second(&mut rig, |s| s.wait_ms(8).tap(Button::Bottom));
    assert_eq!(rig.show().pad, "Pretend", "a bump is no request");
    second(&mut rig, |s| s.down(Button::Options).wait_ms(3_000).up(Button::Options).wait_ms(20));
    assert_eq!(rig.show().pad, "Pretend", "both are needed");
    second(&mut rig, |s| s.down(Button::Share).down(Button::Options).wait_ms(800).up(Button::Share));
    second(&mut rig, |s| s.up(Button::Options).wait_ms(3_000));
    assert_eq!(rig.show().pad, "Pretend", "and for a full second");
    second(&mut rig, |s| s.down(Button::Share).down(Button::Options).wait_ms(3_000));
    assert_eq!(rig.show().pad, "Second");
    assert_eq!(rig.show().mode, Mode::Moving, "the same hold does not switch it off as well");
    assert!(rig.screen.0.borrow().keys.is_empty());
    second(&mut rig, |s| s.up(Button::Options).up(Button::Share).tap(Button::Bottom));
    assert_eq!(rig.screen.0.borrow().keys, [PcKey::MouseLeft]);
}

#[test]
fn a_low_battery_is_told_once_at_each_level() {
    let mut rig = Rig::with_pad();
    let id = *rig.session.pads.keys().next().unwrap();
    let mut told = Vec::new();
    for (percent, charging) in
        [(80, false), (20, false), (19, false), (10, false), (9, false), (30, true), (15, false)]
    {
        rig.session.sign = None;
        rig.tell(Told::Pad(PadEvent::Battery { pad: id, percent, charging }));
        if !rig.sign().is_empty() {
            told.push(percent);
        }
    }
    assert_eq!(told, [20, 10, 15]);
    assert_eq!(rig.show().pad, "Pretend, battery 15 percent");
}

#[test]
fn switching_rumble_off_keeps_the_light() {
    let settings = Settings { rumble: false, ..Settings::default() };
    let mut rig = Rig::with_pad();
    rig.tell(Told::Settings(settings));
    rig.wishes.clear();
    rig.play(|s| s.tap(Button::Top).aim_by(Vec2::new(10.0, 0.0), 200));
    let felt: Vec<&Feel> =
        rig.wishes.iter().filter_map(|w| if let Wish::Feel(_, f) = w { Some(f) } else { None }).collect();
    assert!(!felt.is_empty() && felt.iter().all(|f| matches!(f, Feel::Light(..))), "{felt:?}");
}

fn with_wheel() -> Settings {
    let mut settings = Settings::default();
    settings.brain.wheel = true;
    settings
}

#[test]
fn the_list_of_quick_actions_waits_for_a_long_hold() {
    let mut rig = Rig::with_pad_and(with_wheel());
    rig.play(|s| s.down(Button::L1).wait_ms(200));
    assert!(!rig.show().quick);
    rig.play(|s| s.wait_ms(200));
    assert!(rig.show().quick);
    rig.play(|s| s.up(Button::L1));
    assert!(!rig.show().quick);
}

#[test]
fn switching_off_is_said_and_signs_go_away_by_themselves() {
    let mut rig = Rig::with_pad();
    rig.tell(Told::News(News::OffOrOn));
    assert!(rig.sign().contains("off"), "{}", rig.sign());
    rig.now_us += 10_000_000;
    assert_eq!(rig.sign(), "");
    rig.tell(Told::OutOfReach(true));
    assert!(rig.sign().contains("administrator"));
}

#[test]
fn warnings_are_shown_one_after_the_other_and_good_news_last() {
    let mut rig = Rig::new(Settings::default());
    let warn = |rig: &mut Rig, text: &str| {
        rig.tell(Told::Say(text.into(), Mood::Warning));
    };
    warn(&mut rig, "Started again");
    warn(&mut rig, "Started again");
    warn(&mut rig, "Steam is running");
    rig.tell(Told::Pad(PadEvent::Connected(info(1, "Pretend"))));
    let mut seen = Vec::new();
    for _ in 0..40 {
        seen.push(rig.sign());
        rig.now_us += 500_000;
    }
    seen.dedup();
    assert_eq!(seen.len(), 4, "{seen:?}");
    assert!(seen[1].starts_with("Steam") && seen[2].starts_with("Pretend is on") && seen[3].is_empty());
    warn(&mut rig, "Steam is running");
    warn(&mut rig, "Weak signal");
    rig.tell(Told::News(News::OffOrOn));
    assert!(rig.sign().contains("is off"), "being off matters most: {}", rig.sign());
}

#[test]
fn nothing_typed_ever_reaches_the_log() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.tap(Button::Top).tap(Button::Bottom).tap(Button::Top));
    let logged: Vec<&Wish> = rig.wishes.iter().filter(|w| matches!(w, Wish::Log(_))).collect();
    assert_eq!(logged.len(), 1, "only the controller: {logged:?}");
}

/// Not a check: writes a session that the finished app can play with `--play`,
/// to try it on a text editor.
/// `PLAY_FILE=demo.txt cargo test -p controller save_a_session -- --ignored`
#[test]
#[ignore = "only for making a recording"]
fn save_a_session() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.wait_ms(3_000).tap(Button::RightStick).wait_ms(300).tap(Button::Bottom).wait_ms(500));
    rig.play(|s| s.tap(Button::Top).wait_ms(800));
    let mut chance = Chance::new(5);
    for word in ["the", "controller", "works"] {
        rig.swipe(word, &mut chance);
    }
    rig.play(|s| s.wait_ms(1_500).tap(Button::Options).wait_ms(300));
    // Two sticks: the keys the thumbs rest on, D and K.
    rig.play(|s| s.sticks(Vec2::new(-1.0, 0.0), Vec2::ZERO).pull_left().release_left());
    rig.play(|s| {
        s.sticks(Vec2::ZERO, Vec2::ZERO).tap(Button::Top).wait_ms(1_000).tap(Button::Right).wait_ms(500)
    });
    rig.play(|s| s.down(Button::L1).wait_ms(1_500).up(Button::L1).wait_ms(500));
    // A drag from right to left marks text.
    rig.play(|s| {
        s.sticks(Vec2::ZERO, Vec2::new(0.6, 0.0)).wait_ms(400).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(1_000)
    });
    rig.play(|s| {
        s.down(Button::Share).down(Button::Options).wait_ms(1_300).up(Button::Options).up(Button::Share)
    });
    rig.play(|s| s.wait_ms(4_000));
    std::fs::write(std::env::var_os("PLAY_FILE").unwrap(), recorder::write(&rig.played)).unwrap();
}

#[test]
fn a_changed_screen_is_noticed_while_the_pointer_stays_on_it() {
    let size = Rc::new(std::cell::Cell::new(1920.0));
    let screens = {
        let size = Rc::clone(&size);
        move |_| {
            let area = Area::new(0.0, 0.0, size.get(), 1080.0);
            Some(Place { all: area, free: area, zoom: 1.0, next: area })
        }
    };
    let mut session = Session::new(Pretend::default(), Settings::default(), Arc::default(), screens);
    size.set(2560.0);
    assert_eq!(session.show(0).place.all.max.x, 1920.0);
    session.take(Told::ScreensChanged, 0);
    assert_eq!(session.show(0).place.all.max.x, 2560.0);
    size.set(1280.0);
    session.take(Told::News(News::OtherWindow), 0);
    assert_eq!(session.show(0).place.all.max.x, 1280.0);
}

#[test]
fn many_holes_in_the_readings_are_told_once() {
    let mut rig = Rig::with_pad();
    let hole = |rig: &mut Rig| {
        // The readings of a tenth of a second are lost.
        rig.script.wait_ms(100).take();
        rig.play(|s| s.wait_ms(400));
    };
    (0..3).for_each(|_| hole(&mut rig));
    assert!(!rig.sign().contains("weak"), "{}", rig.sign());
    hole(&mut rig);
    assert!(rig.sign().contains("weak"), "{}", rig.sign());
    rig.session.sign = None;
    (0..9).for_each(|_| hole(&mut rig));
    assert!(!rig.sign().contains("weak"), "once is enough");
}

#[test]
fn a_key_that_stays_down_by_mistake_is_let_go_and_noted() {
    let mut rig = Rig::with_pad();
    rig.wishes.clear();
    // As if the brain had forgotten about it.
    rig.session.sender.carry_out(&[Action::Down(PcKey::Shift)]);
    rig.play(|s| s.wait_ms(8));
    assert!(rig.screen.0.borrow().down.is_empty());
    assert!(rig.wishes.iter().any(|w| matches!(w, Wish::Log(line) if line.contains("Shift"))));
}

#[test]
fn a_creeping_pointer_can_be_fixed_from_the_menu() {
    let mut rig = Rig::with_pad();
    rig.tell(Told::Say("Line 13 makes no sense.".into(), Mood::Warning));
    rig.tell(Told::HoldStill);
    assert!(rig.sign().contains("table"), "what they asked for comes first");
    // Carried to the table first, which must not count as moving.
    rig.play(|s| s.aim_by(Vec2::new(60.0, 20.0), 1_500).wait_ms(3_200));
    assert!(rig.sign().contains("Done"), "{}", rig.sign());
    rig.tell(Told::HoldStill);
    rig.play(|s| s.wait_ms(3_300).aim_by(Vec2::new(40.0, 0.0), 1_500));
    assert!(rig.sign().contains("again"), "{}", rig.sign());
}

#[test]
fn a_real_mouse_moved_while_typing_means_the_text_is_another_one() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.tap(Button::Top).tap(Button::Bottom).wait_ms(20));
    let id = rig.wishes.iter().rev().find_map(|w| if let Wish::Ask(r) = w { Some(r.id) } else { None });
    let offer = Guess { id: id.unwrap(), words: vec!["hello".into()], next: None };
    let typed = rig.screen.0.borrow().text.clone();
    let mut other = |by: i32| {
        rig.screen.0.borrow_mut().pointer.0 += by;
        rig.play(|s| s.wait_ms(20));
        rig.tell(Told::Guess(offer.clone()));
        rig.play(|s| s.tap(Button::Up).wait_ms(20));
        rig.screen.0.borrow().text.clone()
    };
    assert_eq!(other(200), typed, "a word from before the click replaces nothing");
}

#[test]
fn it_looks_for_buttons_only_while_somebody_can_use_them() {
    #[derive(Clone, Default)]
    struct Count(Arc<std::sync::atomic::AtomicUsize>);
    impl Look for Count {
        fn look(&mut self, _: Area) -> Vec<Target> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Vec::new()
        }
    }
    let count = Count::default();
    let mut rig = Rig::with_pad();
    let finder = Finder::start({
        let count = count.clone();
        move || Some(count)
    })
    .unwrap();
    rig.session.board = Arc::clone(finder.board());
    let looks = |rig: &mut Rig, write: &dyn Fn(&mut PadScript) -> &mut PadScript| {
        let before = count.0.load(std::sync::atomic::Ordering::SeqCst);
        for _ in 0..8 {
            rig.play(|s| write(s));
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        count.0.load(std::sync::atomic::Ordering::SeqCst) - before
    };
    // Fewer and fewer of them, as this screen never has anything new.
    assert!(looks(&mut rig, &|s| s.sticks(Vec2::ZERO, Vec2::new(0.5, 0.0)).wait_ms(800)) >= 3);
    rig.play(|s| s.sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(5_000));
    // The last one may still be under way.
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(looks(&mut rig, &|s| s.wait_ms(800)), 0, "it lies on the table");
    rig.play(|s| s.tap(Button::Top));
    assert_eq!(looks(&mut rig, &|s| s.pull_left().wait_ms(400).release_left().wait_ms(400)), 0, "typing");
    rig.play(|s| s.tap(Button::Right));
    let without = brain::Preferences { lock_on: false, ..Settings::default().brain };
    rig.tell(Told::Settings(Settings { brain: without, ..Settings::default() }));
    assert_eq!(looks(&mut rig, &|s| s.sticks(Vec2::ZERO, Vec2::new(0.5, 0.0)).wait_ms(800)), 0, "not wanted");
}

#[test]
fn a_controller_that_drops_out_again_and_again_has_a_weak_signal() {
    let mut rig = Rig::with_pad();
    let id = rig.session.active.unwrap();
    for _ in 0..4 {
        rig.tell(Told::Pad(PadEvent::Lost(id)));
        rig.script.wait_ms(400).take();
        rig.tell(Told::Pad(PadEvent::Connected(PadInfo { id, ..info(0, "Pretend") })));
        rig.play(|s| s.wait_ms(800));
    }
    assert!(rig.sign().contains("weak"), "{}", rig.sign());
}

#[test]
fn the_window_gets_the_hands_only_while_it_is_open() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.down(Button::Left).sticks(Vec2::new(0.5, 0.0), Vec2::ZERO));
    assert_eq!(rig.session.show(rig.now_us).live, None);
    rig.tell(Told::Window(true));
    let show = rig.session.show(rig.now_us);
    let live = show.live.unwrap();
    assert!(live.buttons.has(Button::Left));
    assert_eq!(live.sticks, [Vec2::new(0.5, 0.0), Vec2::ZERO]);
    let device = show.device.unwrap();
    assert_eq!((device.name.as_str(), device.link, device.gyro), ("Pretend", Link::Wireless, true));
    rig.tell(Told::Pad(PadEvent::Lost(rig.session.active.unwrap())));
    let show = rig.session.show(rig.now_us);
    assert_eq!((show.live, show.device), (None, None));
}

#[test]
fn clicks_are_learned_and_handed_over_a_while_later() {
    let mut rig = Rig::with_pad_and(Settings::default());
    rig.tell(Told::Program(5));
    rig.finder.board().ask(Area::new(0.0, 0.0, 1920.0, 1080.0));
    std::thread::sleep(std::time::Duration::from_millis(100));
    rig.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(200));
    assert!(BUTTON.contains(rig.session.sender.pointer()), "{:?}", rig.session.sender.pointer());
    assert_eq!(rig.session.show(rig.now_us).aim, Some(BUTTON));
    assert_eq!(rig.session.learned(rig.now_us, true), None, "nothing was clicked yet");
    rig.play(|s| s.tap(Button::Bottom));
    assert_eq!(rig.session.learned(rig.now_us, false), None, "not at once, to spare the disk");
    rig.play(|s| s.wait_ms(21_000));
    let learned = rig.session.learned(rig.now_us, false).unwrap();
    assert!(learned.to_text().contains("program 5\n"));
    assert_eq!(rig.session.learned(rig.now_us, true), None);
    rig.tell(Told::Habits(Box::default()));
    assert!(rig.session.brain.habits().is_empty());
}

#[test]
fn the_frame_can_be_switched_off() {
    let mut rig = Rig::with_pad_and(Settings { frame: false, ..Settings::default() });
    rig.finder.board().ask(Area::new(0.0, 0.0, 1920.0, 1080.0));
    std::thread::sleep(std::time::Duration::from_millis(100));
    rig.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)));
    assert_eq!(rig.session.show(rig.now_us).aim, None);
}

#[test]
fn the_light_turns_orange_when_the_battery_is_nearly_empty() {
    let mut rig = Rig::with_pad_and(with_wheel());
    let pad = rig.session.active.unwrap();
    let mut lights = |percent, charging| {
        rig.wishes.clear();
        rig.tell(Told::Pad(PadEvent::Battery { pad, percent, charging }));
        rig.wishes.iter().filter(|w| matches!(w, Wish::Feel(_, Feel::Light(..)))).cloned().collect::<Vec<_>>()
    };
    assert_eq!(lights(50, false), []);
    assert_eq!(lights(10, false), [Wish::Feel(pad, LOW_LIGHT)]);
    assert_eq!(lights(9, false), [], "once is enough");
    assert_ne!(lights(10, true), [], "charging brings the usual colour back");
    lights(5, false);
    rig.wishes.clear();
    rig.play(|s| s.down(Button::L1));
    assert!(rig.wishes.contains(&Wish::Feel(pad, LOW_LIGHT)), "also when the mode changes");
}

#[test]
fn the_light_sleeps_with_the_controller_on_the_table_and_wakes_in_the_hand() {
    let mut desk = Rig::with_pad_and(Settings { sleep_light: true, ..Settings::default() });
    let lights = |desk: &mut Rig| {
        let all = std::mem::take(&mut desk.wishes);
        let lights = all.into_iter().filter_map(|w| match w {
            Wish::Feel(_, Feel::Light(r, g, b)) => Some([r, g, b]),
            Wish::Ask(_)
            | Wish::Feel(..)
            | Wish::Log(_)
            | Wish::Open(_)
            | Wish::Command(_)
            | Wish::Read
            | Wish::Menu(_) => None,
        });
        lights.collect::<Vec<_>>()
    };
    desk.play(|s| s.wait_ms(1_000));
    lights(&mut desk);
    desk.play(|s| s.wait_ms(43_000));
    assert_eq!(lights(&mut desk), Vec::<[u8; 3]>::new(), "not yet");
    desk.play(|s| s.wait_ms(3_000));
    assert_eq!(lights(&mut desk), [[0, 0, 0]], "it goes out once");
    desk.play(|s| s.tap(Button::Right).wait_ms(100));
    assert_eq!(lights(&mut desk).len(), 1, "and comes back once");
    desk.play(|s| s.wait_ms(46_000));
    assert_eq!(lights(&mut desk), [[0, 0, 0]]);
    desk.tell(Told::Settings(Settings::default()));
    desk.play(|s| s.tap(Button::Right).wait_ms(100));
    assert!(lights(&mut desk).iter().any(|light| *light != [0, 0, 0]), "it does not stay dark");
    desk.play(|s| s.wait_ms(60_000));
    assert!(lights(&mut desk).iter().all(|light| *light != [0, 0, 0]), "only for those who want it");
}

#[test]
fn the_window_learns_how_well_it_knows_somebody() {
    let mut desk = Rig::with_pad();
    assert_eq!(desk.show().learned, None);
    desk.tell(Told::Day(20_000)).tell(Told::Window(true)).tell(Told::Program(5));
    assert_eq!(desk.show().learned.unwrap().known, 0.0);
    desk.finder.board().ask(Area::new(0.0, 0.0, 1920.0, 1080.0));
    std::thread::sleep(std::time::Duration::from_millis(100));
    desk.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(200));
    desk.play(|s| s.tap(Button::Bottom).wait_ms(50));
    let learned = desk.show().learned.unwrap();
    assert_eq!(learned.days.len(), 1, "{learned:?}");
}

#[test]
fn the_dot_follows_the_pointer_while_it_is_on() {
    let mut settings = Settings::default();
    settings.brain.layout = brain::Layout::for_slides();
    let mut desk = Rig::with_pad_and(settings);
    assert_eq!((desk.show().laser, desk.show().pointer), (false, None));
    desk.play(|s| s.tap(Button::R1));
    let show = desk.show();
    assert!(show.laser && show.pointer.is_some());
}

#[test]
fn the_real_mouse_teaches_only_when_asked_to() {
    for learn_mouse in [false, true] {
        let mut rig = Rig::new(Settings { learn_mouse, ..Settings::default() });
        rig.play(|s| s.wait_ms(1_500));
        rig.session.take(Told::Mouse(None), 2_000_000);
        std::thread::sleep(std::time::Duration::from_millis(100));
        // The one button of the pretend screen.
        rig.session.take(Told::Mouse(Some(BUTTON.middle())), 2_100_000);
        assert_eq!(rig.session.learned(2_100_000, true).is_some(), learn_mouse);
    }
}

#[test]
fn what_was_said_is_typed_only_while_speaking_is_still_open() {
    let mut settings = Settings::default();
    settings.brain.own_voice = true;
    let mut rig = Rig::with_pad_and(settings);
    rig.tell(Told::Dictated("too early".into()));
    rig.play(|s| s.tap(Button::Top).tap(Button::Top));
    rig.tell(Told::Dictated("hello ".into()));
    rig.play(|s| s.tap(Button::Right));
    rig.tell(Told::Dictated("too late".into()));
    assert_eq!(String::from_utf16_lossy(&rig.screen.0.borrow().text), "hello ");
}

/// Holds nothing on the pad for this long, and says what is down then.
fn down_after(rig: &mut Rig, ms: u64) -> Vec<PcKey> {
    rig.play(|s| s.wait_ms(ms));
    rig.session.held().iter().copied().collect()
}

#[test]
fn drag_lock_holds_with_empty_hands_and_lets_go_again() {
    let mut settings = Settings::default();
    settings.brain.layout.set(Button::Top, Does::DragLock);
    let mut rig = Rig::with_pad_and(settings);
    rig.play(|s| s.tap(Button::Top));
    assert_eq!(down_after(&mut rig, 5_000), [PcKey::MouseLeft]);
    rig.play(|s| s.tap(Button::Top));
    assert_eq!(down_after(&mut rig, 100), []);
    // A click drops it too.
    rig.play(|s| s.tap(Button::Top).wait_ms(100).tap(Button::Bottom));
    assert_eq!(down_after(&mut rig, 100), []);
    // A game comes to the front, then the person switches the app off.
    for (news, back) in [
        (News::Game(true), News::Game(false)),
        (News::OffOrOn, News::OffOrOn),
        (News::Locked(true), News::Locked(false)),
    ] {
        rig.play(|s| s.tap(Button::Top));
        assert_eq!(down_after(&mut rig, 100), [PcKey::MouseLeft]);
        rig.tell(Told::News(news));
        assert!(rig.session.held().is_empty(), "{news:?}");
        rig.tell(Told::News(back));
        rig.play(|s| s.wait_ms(100));
    }
    // Forgotten, it lets go by itself.
    rig.play(|s| s.tap(Button::Top));
    assert_eq!(down_after(&mut rig, 59_000), [PcKey::MouseLeft]);
    assert_eq!(down_after(&mut rig, 2_000), []);
    // And the controller goes away.
    rig.play(|s| s.tap(Button::Top));
    let id = rig.script.wait_ms(4).take()[0].pad;
    rig.tell(Told::Pad(PadEvent::Lost(id)));
    assert!(rig.session.held().is_empty());
}

#[test]
fn while_the_menu_is_open_nothing_else_reaches_the_pc() {
    let mut rig = Rig::with_pad_and(Settings::default());
    rig.wishes.clear();
    rig.play(|s| s.tap(Button::Home).wait_ms(100));
    assert_eq!(rig.show().mode, Mode::Menu);
    let before = (rig.screen.0.borrow().pointer, rig.screen.0.borrow().keys.len());
    rig.play(|s| {
        s.sticks(Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0))
            .wait_ms(300)
            .sticks(Vec2::ZERO, Vec2::ZERO)
            .tap(Button::Down)
            .tap(Button::R1)
            .tap(Button::Left)
            .tap(Button::Top)
            .tap(Button::Options)
            .tap(Button::Share)
    });
    assert_eq!((rig.screen.0.borrow().pointer, rig.screen.0.borrow().keys.len()), before);
    rig.play(|s| s.tap(Button::Bottom).wait_ms(100));
    assert_eq!(rig.show().mode, Mode::Moving);
    assert_eq!(rig.screen.0.borrow().keys.len(), before.1, "the choosing press does not click");
    let chores: Vec<MenuStep> =
        rig.wishes.iter().filter_map(|w| if let Wish::Menu(c) = w { Some(*c) } else { None }).collect();
    use MenuStep::{Choose, Close, Down, GroupAfter, Open};
    assert_eq!(chores.first(), Some(&Open));
    assert!(chores.ends_with(&[Choose, Close]), "{chores:?}");
    assert!(chores.contains(&Down) && chores.contains(&GroupAfter));
    // The back button and the opening button close it without choosing.
    for close in [Button::Right, Button::Home] {
        rig.play(|s| s.tap(Button::Home).wait_ms(100).tap(close).wait_ms(100));
        assert_eq!(rig.show().mode, Mode::Moving, "{close:?}");
    }
    assert_eq!(rig.screen.0.borrow().keys.len(), before.1);
}

#[test]
fn an_action_from_the_menu_runs_and_slow_means_slow() {
    let mut settings = Settings::default();
    settings.brain.layout.set(Button::Top, Does::SlowPointer);
    let mut rig = Rig::with_pad_and(settings);
    rig.tell(Told::Run(Does::Paste));
    assert_eq!(rig.screen.0.borrow().keys, [PcKey::Ctrl, PcKey::V]);
    let mut moved = |slow: bool| {
        let from = rig.screen.0.borrow().pointer.0;
        if slow {
            rig.play(|s| s.down(Button::Top));
        }
        rig.play(|s| s.sticks(Vec2::ZERO, Vec2::new(-0.5, 0.0)).wait_ms(300).sticks(Vec2::ZERO, Vec2::ZERO));
        rig.play(|s| s.up(Button::Top).wait_ms(100));
        from - rig.screen.0.borrow().pointer.0
    };
    let (usual, slow) = (moved(false), moved(true));
    assert!(slow > 0 && slow * 2 < usual, "{slow} of {usual}");
}

/// With speaking on this PC, and a button each for commands and reading.
fn speaking_here(own_voice: bool) -> Rig {
    let mut settings = Settings::default();
    settings.brain.own_voice = own_voice;
    settings.brain.layout.set(Button::Left, Does::SayCommand);
    settings.brain.layout.set(Button::Share, Does::ReadAloud);
    Rig::with_pad_and(settings)
}

#[test]
fn a_command_is_understood_and_not_typed() {
    let mut rig = speaking_here(true);
    rig.play(|s| s.tap(Button::Left));
    assert_eq!(rig.session.brain.mode(), Mode::Writing { listening: true });
    assert!(rig.show().commanding);
    rig.play(|s| s.tap(Button::Left));
    rig.tell(Told::Dictated("Close tab.".into()));
    assert!(rig.wishes.contains(&Wish::Command("Close tab.".into())));
    assert_eq!(rig.session.brain.mode(), Mode::Moving, "the line closes");
    assert_eq!(rig.text(), "");
    rig.tell(Told::Run(Does::CloseTab));
    assert_eq!(rig.screen.0.borrow().keys, [PcKey::Ctrl, PcKey::W]);
    assert!(rig.screen.0.borrow().down.is_empty());
}

#[test]
fn without_the_model_a_command_says_how_to_get_it() {
    let mut rig = speaking_here(false);
    rig.play(|s| s.tap(Button::Left).wait_ms(20));
    assert_eq!(rig.session.brain.mode(), Mode::Moving);
    assert_eq!(rig.sign(), signs::NO_COMMANDS);
    assert_eq!(rig.screen.0.borrow().keys, [], "Windows is not asked to listen");
}

#[test]
fn reading_aloud_is_asked_for_once_a_press() {
    let mut rig = speaking_here(true);
    rig.play(|s| s.tap(Button::Share).wait_ms(20).tap(Button::Share).wait_ms(20));
    assert_eq!(rig.wishes.iter().filter(|w| **w == Wish::Read).count(), 2);
}

#[test]
fn scratch_that_takes_back_only_what_was_just_dictated() {
    let mut rig = speaking_here(true);
    let say = |rig: &mut Rig, words: &str| {
        rig.play(|s| s.tap(Button::Top).tap(Button::Top));
        rig.tell(Told::Dictated(words.into()));
    };
    say(&mut rig, "Hello.");
    say(&mut rig, "Bye now.");
    say(&mut rig, "Scratch that.");
    assert_eq!(rig.text(), "Hello. ");
    say(&mut rig, "Scratch that.");
    assert_eq!(rig.text(), "Hello. ", "only once");
    say(&mut rig, "Again.");
    // A click may have put the typing place somewhere else. Closed first,
    // because an open line is not in the way of the pointer.
    rig.play(|s| s.tap(Button::Right).tap(Button::Bottom));
    say(&mut rig, "Scratch that.");
    assert_eq!(rig.text(), "Hello. Again. ");
    // The real mouse went somewhere else, most likely to click there.
    say(&mut rig, "More.");
    rig.screen.0.borrow_mut().pointer.0 += 200;
    say(&mut rig, "Scratch that.");
    assert_eq!(rig.text(), "Hello. Again. More. ");
    say(&mut rig, "One. New line. Two.");
    assert_eq!(rig.text(), "Hello. Again. More. One.Two. ");
    assert!(rig.screen.0.borrow().keys.ends_with(&[PcKey::Shift, PcKey::Enter]));
}
