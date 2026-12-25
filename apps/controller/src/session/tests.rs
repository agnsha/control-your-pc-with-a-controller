use super::*;
use model::{Button, Link, PadAbilities, PadFamily, Target, TargetKind};
use pretend::PadScript;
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
    fn send(&mut self, strokes: &[Stroke]) {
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
    }
    fn pointer(&self) -> Option<(i32, i32)> {
        Some(self.0.borrow().pointer)
    }
}

struct OneButton;

const BUTTON: Area = Area::new(900.0, 500.0, 1000.0, 540.0);

impl Look for OneButton {
    fn look(&mut self, _: Area) -> Vec<Target> {
        vec![Target { area: BUTTON, kind: TargetKind::Click }]
    }
}

struct Rig {
    session: Session<Pretend>,
    screen: Pretend,
    script: PadScript,
    finder: Finder,
    wishes: Vec<Wish>,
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
        let place = Place { all: area, free: area, zoom: 1.0 };
        let board = Arc::clone(finder.board());
        let session = Session::new(screen.clone(), settings, board, move |_| Some(place));
        let mut rig =
            Self { session, screen, script: PadScript::new(), finder, wishes: Vec::new(), now_us: 0 };
        rig.play(|s| s.wait_ms(4));
        rig
    }

    fn with_pad() -> Self {
        let mut rig = Self::new(Settings::default());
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
            self.tell(Told::Pad(PadEvent::Record(record)));
            self.session.look_around(record.time_us);
        }
        self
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
fn another_controller_takes_over_only_when_it_is_used() {
    let mut rig = Rig::with_pad();
    let mut other = PadScript::new();
    other.wait_ms(8).down(Button::Bottom).up(Button::Bottom).tap(Button::Bottom);
    let mut readings = other.take();
    readings.iter_mut().for_each(|r| r.pad = PadId(77));
    rig.tell(Told::Pad(PadEvent::Connected(info(77, "Second"))));
    assert_eq!(rig.show().pad, "Pretend");
    for record in readings {
        rig.tell(Told::Pad(PadEvent::Record(record)));
    }
    assert_eq!(rig.show().pad, "Second");
    let clicks = rig.screen.0.borrow().keys.len();
    assert_eq!(clicks, 1, "the press that took over does not click, the next one does");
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

#[test]
fn the_list_of_quick_actions_waits_for_a_long_hold() {
    let mut rig = Rig::with_pad();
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
    rig.tell(Told::News(News::SwitchOff(true)));
    assert!(rig.sign().contains("off"), "{}", rig.sign());
    rig.now_us += 10_000_000;
    assert_eq!(rig.sign(), "");
    rig.tell(Told::OutOfReach);
    assert!(rig.sign().contains("administrator"));
}

#[test]
fn nothing_typed_ever_reaches_the_log() {
    let mut rig = Rig::with_pad();
    rig.play(|s| s.tap(Button::Top).tap(Button::Bottom).tap(Button::Top));
    let logged: Vec<&Wish> = rig.wishes.iter().filter(|w| matches!(w, Wish::Log(_))).collect();
    assert_eq!(logged.len(), 1, "only the controller: {logged:?}");
}
