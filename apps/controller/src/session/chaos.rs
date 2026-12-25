//! Everything at once: random buttons, controllers that come and go, locks,
//! games, changed settings, late guesses and a desktop that takes no input.

use super::*;
use crate::settings::Choices;
use model::{
    Button, ButtonSet, Link, MotionSample, PadAbilities, PadFamily, Target, TargetKind, Touch, Vec3,
};
use pretend::Chance;
use sender::Stroke;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use targets::{Finder, Look};

/// What Windows would have down, and whether it takes anything right now.
#[derive(Default)]
struct Pc {
    down: RefCell<BTreeSet<PcKey>>,
    pointer: Cell<(i32, i32)>,
    deaf: Cell<bool>,
    strokes: Cell<u64>,
    /// Letters and lines that were typed, and how many were taken back.
    typed: Cell<usize>,
    erased: Cell<usize>,
}

#[derive(Clone, Default)]
struct Wire(Rc<Pc>);

impl Outlet for Wire {
    fn send(&mut self, strokes: &[Stroke]) -> usize {
        if self.0.deaf.get() {
            return 0;
        }
        self.0.strokes.set(self.0.strokes.get() + strokes.len() as u64);
        for stroke in strokes {
            match *stroke {
                Stroke::MoveTo(x, y) => self.0.pointer.set((x.clamp(-1280, 1919), y.clamp(0, 1079))),
                Stroke::Letter(_, true) => self.0.typed.set(self.0.typed.get() + 1),
                Stroke::Backspace(true) => self.0.erased.set(self.0.erased.get() + 1),
                Stroke::Key(key, true) => {
                    self.0.typed.set(self.0.typed.get() + usize::from(key == PcKey::Enter));
                    self.0.down.borrow_mut().insert(key);
                }
                Stroke::Key(key, false) => {
                    self.0.down.borrow_mut().remove(&key);
                }
                Stroke::Letter(..) | Stroke::Backspace(_) | Stroke::Wheel(_) | Stroke::WheelSideways(_) => {}
            }
        }
        strokes.len()
    }
    fn carry_window(&mut self, _: (i32, i32), _: (i32, i32)) {}
    fn pointer(&self) -> Option<(i32, i32)> {
        (!self.0.deaf.get()).then(|| self.0.pointer.get())
    }
}

struct Rows;

impl Look for Rows {
    fn look(&mut self, screen: Area) -> Vec<Target> {
        let kinds = [TargetKind::Click, TargetKind::Text, TargetKind::Scroll];
        let at = |i: usize| screen.min + Vec2::new((i % 8) as f32 * 150.0, (i / 8) as f32 * 90.0);
        (0..60)
            .map(|i| Target::new(Area { min: at(i), max: at(i) + Vec2::new(90.0, 30.0) }, kinds[i % 3]))
            .collect()
    }
}

/// Two screens side by side, the left one enlarged.
fn screens(at: Vec2) -> Option<Place> {
    let place = |all: Area, zoom, next| Place {
        all,
        free: Area { max: all.max - Vec2::new(0.0, 48.0), ..all },
        zoom,
        next,
    };
    Some(if at.x < 0.0 {
        place(Area::new(-1280.0, 0.0, 0.0, 720.0), 1.5, Area::new(0.0, 0.0, 1920.0, 1080.0))
    } else {
        place(Area::new(0.0, 0.0, 1920.0, 1080.0), 1.0, Area::new(-1280.0, 0.0, 0.0, 720.0))
    })
}

struct Storm {
    chance: Chance,
    pc: Wire,
    session: Session<Wire>,
    /// Kept so the board stays alive.
    _finder: Finder,
    now_us: u64,
    /// What each of the two pads is doing.
    hands: [PadRecord; 2],
    asked: Vec<u64>,
    wild: bool,
}

impl Storm {
    fn new(seed: u64, wild: bool) -> Self {
        let pc = Wire::default();
        let finder = Finder::start(|| Some(Rows)).unwrap();
        let session = Session::new(pc.clone(), Settings::default(), Arc::clone(finder.board()), screens);
        let hands = [0, 1].map(|id| PadRecord::at_rest(PadId(id), 0));
        Self {
            chance: Chance::new(seed),
            pc,
            session,
            _finder: finder,
            now_us: 1,
            hands,
            asked: vec![],
            wild,
        }
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.chance.below(n) == 0
    }

    fn tell(&mut self, told: Told) {
        let note = format!("{told:?}");
        for wish in self.session.take(told, self.now_us) {
            match wish {
                Wish::Ask(request) => self.asked.push(request.id),
                Wish::Log(line) => assert!(!line.contains("a mistake"), "{line} after {note}"),
                Wish::Feel(..) | Wish::Open(_) | Wish::Command(_) | Wish::Read | Wish::Menu(_) => {}
            }
        }
    }

    fn connect(&mut self, id: usize) {
        let all = |has| PadAbilities {
            gyro: has,
            accelerometer: has,
            touchpad: has,
            light: has,
            rumble: true,
            trigger_rumble: !has,
        };
        let family = [PadFamily::DualShock4, PadFamily::Xbox][id];
        let link = [Link::Wireless, Link::Cable][self.chance.below(2)];
        let info =
            PadInfo { id: PadId(id as u32), name: "Pad".into(), family, abilities: all(id == 0), link };
        self.tell(Told::Pad(PadEvent::Connected(info)));
    }

    fn stick(&mut self) -> Vec2 {
        match self.chance.below(4) {
            0 | 1 => Vec2::ZERO,
            2 => Vec2::new(self.chance.bell(0.1), self.chance.bell(0.1)),
            _ => Vec2::new(self.chance.unit() * 2.0 - 1.0, self.chance.unit() * 2.0 - 1.0),
        }
    }

    fn new_hands(&mut self, id: usize) {
        let mut hand = self.hands[id];
        match self.chance.below(9) {
            0 => hand.left_stick = self.stick(),
            1 => hand.right_stick = self.stick(),
            2 => hand.left_trigger = [0.0, 0.5, 1.0][self.chance.below(3)],
            3 => hand.right_trigger = [0.0, 0.5, 1.0][self.chance.below(3)],
            4 => {
                let finger =
                    |c: &mut Chance| (c.below(2) == 0).then(|| Touch { at: Vec2::new(c.unit(), c.unit()) });
                hand.touches = [finger(&mut self.chance), finger(&mut self.chance)];
            }
            5 => hand = PadRecord::at_rest(hand.pad, 0),
            6 => hand.buttons = ButtonSet::from_bits(self.chance.next() as u32 & self.chance.next() as u32),
            _ => hand.buttons = ButtonSet::from_bits(hand.buttons.bits() ^ (1 << self.chance.below(17))),
        }
        self.hands[id] = hand;
    }

    fn read(&mut self, id: usize) {
        let mut record = self.hands[id];
        record.time_us = self.now_us;
        if id == 0 {
            let spread = if self.one_in(6) { 200.0 } else { 3.0 };
            let turn = |c: &mut Chance| Vec3::new(c.bell(spread), c.bell(spread), c.bell(spread));
            let mut gyro = turn(&mut self.chance);
            if self.wild && self.one_in(20) {
                gyro.x = [f32::NAN, f32::INFINITY, 1e30, -1e30][self.chance.below(4)];
            }
            // Its own clock sometimes jumps, as after a gap.
            let own = if self.one_in(200) { self.chance.next() } else { self.now_us };
            record.motion =
                Some(MotionSample { gyro, accel: Some(Vec3::new(0.0, 1.0, 0.0)), sensor_time_us: own });
        }
        self.tell(Told::Pad(PadEvent::Record(record)));
    }

    /// Speaks a few times, with other things in between. What is taken back
    /// is always exactly what was dictated last, and only if nothing happened
    /// since that may have put the typing somewhere else.
    fn dictate(&mut self) {
        const SAID: [&str; 9] = [
            "Hello there.",
            "Scratch that.",
            "scratch that",
            "One. New line. Two.",
            "New paragraph.",
            "नमस्ते, कैसे हो?",
            "Um, uh.",
            "...",
            "",
        ];
        self.pc.0.deaf.set(false);
        self.tell(Told::Run(brain::Does::Speak));
        self.tell(Told::News(News::Listening(false)));
        // Another program, so nothing from before counts.
        let mut program = 10 + self.now_us;
        self.tell(Told::Program(program));
        let mut last = 0;
        for _ in 0..self.chance.below(12) {
            match self.chance.below(8) {
                0 => {
                    program += 1;
                    self.tell(Told::Program(program));
                }
                1 => {
                    let (x, y) = self.pc.0.pointer.get();
                    // Never back to a place where it has just been.
                    self.pc.0.pointer.set((if x > 1_800 { x - 3_000 } else { x + 70 }, y));
                }
                2 => self.now_us += 61_000_000,
                _ => {
                    let pc = Rc::clone(&self.pc.0);
                    let (typed, erased) = (pc.typed.get(), pc.erased.get());
                    let said = SAID[self.chance.below(SAID.len())];
                    self.tell(Told::Dictated(said.to_owned()));
                    let (typed, erased) = (pc.typed.get() - typed, pc.erased.get() - erased);
                    assert!(erased == 0 || (erased == last && typed == 0), "{erased} of {last} taken back");
                    if typed + erased > 0 {
                        last = typed;
                    }
                    continue;
                }
            }
            last = 0;
        }
    }

    fn surprise(&mut self) {
        let id = self.chance.below(2);
        let told = match self.chance.below(23) {
            0 => Told::Pad(PadEvent::Lost(PadId(id as u32))),
            1 | 2 => return self.connect(id),
            3 => Told::News(News::Locked(self.one_in(3))),
            4 => Told::News(News::Game(self.one_in(3))),
            5 => Told::News(News::OtherWindow),
            6 => Told::News(News::OffOrOn),
            7 => Told::OutOfReach(self.one_in(3)),
            8 => Told::ScreensChanged,
            9 => Told::HoldStill,
            10 => {
                let mut layout = brain::Layout::default();
                for button in brain::Layout::BUTTONS {
                    // The keyboard takes most of the hands' work, so the top
                    // button often opens it.
                    let does = brain::Does::ALL[self.chance.below(brain::Does::ALL.len())];
                    let keyboard = button == Button::Top && self.one_in(2);
                    layout.set(button, if keyboard { brain::Does::Keyboard } else { does });
                    if self.one_in(2) {
                        layout.set_held(button, brain::Does::ALL[self.chance.below(brain::Does::ALL.len())]);
                    }
                }
                let brain = brain::Preferences {
                    layout,
                    shortcuts: std::array::from_fn(|_| match self.chance.below(3) {
                        0 => brain::Shortcut::Unset,
                        1 => brain::Shortcut::Open,
                        _ => brain::Chord::parse("Ctrl+Shift+Win+Q")
                            .map_or(brain::Shortcut::Unset, brain::Shortcut::Keys),
                    }),
                    magnet: self.chance.unit(),
                    slices: std::array::from_fn(|_| {
                        brain::Does::ALL[self.chance.below(brain::Does::ALL.len())]
                    }),
                    hop: self.one_in(2),
                    glide: self.one_in(2),
                    find: self.one_in(2),
                    next: self.one_in(2),
                    reach: 0.2 + self.chance.unit() * 4.8,
                    swipes: self.one_in(2),
                    swipe_speed: 0.2 + self.chance.unit() * 4.8,
                    wheel: self.one_in(2),
                    gestures: self.one_in(2),
                    aim_speed: self.chance.below(12),
                    lock_on: self.one_in(2),
                    pointer_speed: 0.2 + self.chance.unit() * 4.8,
                    scroll_speed: 0.2 + self.chance.unit() * 4.8,
                    own_voice: self.one_in(2),
                };
                let (frame, sleep_light) = (self.one_in(2), self.one_in(2));
                Told::Settings(Settings { brain, frame, sleep_light, ..Settings::default() })
            }
            11 => {
                let percent = self.chance.below(101) as u8;
                Told::Pad(PadEvent::Battery { pad: PadId(id as u32), percent, charging: self.one_in(2) })
            }
            12 => Told::Pad(PadEvent::Trouble("odd".into())),
            13 => Told::News(News::Listening(self.one_in(2))),
            14 => Told::Program(self.chance.below(5) as u64),
            15 => Told::Window(self.one_in(2)),
            17 => Told::Day(self.chance.below(40_000) as u32),
            16 => {
                let habits = self.session.learned(self.now_us, true).unwrap_or_default();
                assert_eq!(brain::Habits::from_text(&habits.to_text()).unwrap().to_text(), habits.to_text());
                Told::Habits(Box::new(habits))
            }
            21 | 22 => return self.dictate(),
            19 | 20 => Told::Run(brain::Does::ALL[self.chance.below(brain::Does::ALL.len())]),
            _ => {
                let deaf = self.one_in(3);
                self.pc.0.deaf.set(deaf);
                return;
            }
        };
        self.tell(told);
    }

    fn round(&mut self) {
        self.now_us += match self.chance.below(100) {
            0 => 300_000,
            1 => 0,
            _ => 4_000,
        };
        if self.one_in(25) {
            self.new_hands(0);
        }
        if self.one_in(60) {
            self.new_hands(1);
        }
        if self.one_in(400) {
            self.surprise();
        }
        self.read(0);
        if self.one_in(2) {
            self.read(1);
        }
        if let Some(id) = self.asked.pop()
            && self.one_in(2)
        {
            let words = vec!["hello".to_owned(), "help".to_owned()];
            self.tell(Told::Guess(Guess { id, words, next: None }));
        }
        self.session.look_around(self.now_us);
        let show = self.session.show(self.now_us);
        let down = self.pc.0.down.borrow();
        let deaf = self.pc.0.deaf.get();
        if matches!(show.mode, Mode::Off(_)) && !deaf {
            assert!(down.is_empty(), "{down:?} while {:?}", show.mode);
        }
        if show.mode == Mode::Menu && !deaf {
            assert!(down.is_empty(), "{down:?} while the menu is open");
        }
        if !deaf {
            assert_eq!(&*down, self.session.held(), "Windows and the app disagree");
        }
        assert!(show.sign.is_none_or(|(text, _)| !text.is_empty()));
    }

    /// Lets go of everything; then nothing may be down.
    fn calm(&mut self) {
        self.pc.0.deaf.set(false);
        self.hands = [0, 1].map(|id| PadRecord::at_rest(PadId(id), 0));
        for _ in 0..3 {
            self.now_us += 4_000;
            self.read(0);
            self.read(1);
            self.session.look_around(self.now_us);
        }
        // But for the left button under drag lock.
        let meant = self.session.brain.dragging();
        let down = self.pc.0.down.borrow();
        assert!(down.iter().all(|key| meant && *key == PcKey::MouseLeft), "{down:?}");
        assert_eq!(&*down, self.session.held());
    }

    fn hold(&mut self, buttons: &[Button], ms: u64) {
        self.hands[0].buttons = ButtonSet::EMPTY;
        for button in buttons {
            self.hands[0].buttons.set(*button, true);
        }
        for _ in 0..ms / 4 {
            self.now_us += 4_000;
            self.read(0);
        }
        self.hands[0].buttons = ButtonSet::EMPTY;
        self.now_us += 4_000;
        self.read(0);
    }

    /// Whatever happened, a person must be able to go on as usual.
    fn still_works(&mut self) {
        self.calm();
        for id in 0..2 {
            self.tell(Told::Pad(PadEvent::Lost(PadId(id))));
        }
        self.tell(Told::Settings(Settings::default()));
        self.connect(0);
        self.tell(Told::OutOfReach(false));
        self.tell(Told::News(News::Locked(false)));
        self.tell(Told::News(News::Game(false)));
        self.hold(&[], 40);
        if self.session.show(self.now_us).mode == Mode::Off(brain::OffReason::Person) {
            self.hold(&[Button::Share, Button::Options], 1_200);
        }
        assert_eq!(self.session.show(self.now_us).mode, Mode::Moving);
        self.hold(&[], 40);
        self.hands[0].buttons.set(Button::Bottom, true);
        self.now_us += 4_000;
        self.read(0);
        assert_eq!(*self.pc.0.down.borrow(), BTreeSet::from([PcKey::MouseLeft]));
        self.hold(&[], 40);
        self.pc.0.pointer.set((500, 500));
        self.hands[0].right_stick = Vec2::new(0.6, 0.8);
        self.hold(&[], 1_000);
        assert!(self.pc.0.pointer.get().1 > 520, "the stick moves the pointer");
        self.calm();
    }
}

fn storms(seeds: std::ops::Range<u64>, wild: bool) -> u64 {
    let mut strokes = 0;
    for seed in seeds {
        let went = std::panic::catch_unwind(|| {
            let mut storm = Storm::new(seed, wild);
            storm.connect(0);
            storm.connect(1);
            for i in 1..=6_000 {
                storm.round();
                if i % 1_000 == 0 {
                    storm.calm();
                }
            }
            storm.still_works();
            storm.pc.0.strokes.get()
        });
        strokes += went.unwrap_or_else(|_| panic!("storm {seed} broke something"));
    }
    strokes
}

#[test]
fn nothing_gets_stuck_in_a_storm() {
    assert!(storms(0..60, false) > 10_000, "the storms did something");
}

#[test]
fn nonsense_from_the_sensors_breaks_nothing() {
    assert!(storms(1_000..1_040, true) > 10_000);
}

/// Memory this program uses, in kilobytes.
#[cfg(target_os = "linux")]
fn memory_kb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with("VmRSS")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

/// Eight hours of use in a minute or so. Run with `--release -- --ignored`.
#[test]
#[ignore = "takes long"]
#[cfg(target_os = "linux")]
fn a_working_day_needs_no_more_memory_at_the_end() {
    let mut storm = Storm::new(8, false);
    storm.connect(0);
    let mut early = 0;
    for i in 0..7_200_000_u64 {
        storm.round();
        if i == 720_000 {
            early = memory_kb();
        }
    }
    storm.calm();
    storm.asked.clear();
    let late = memory_kb();
    println!("{early} kB after 48 minutes, {late} kB after 8 hours");
    assert!(late < early + 2_000);
}

/// Lines from pieces that could mean something, and pieces that can't.
fn garbage(chance: &mut Chance) -> String {
    const PIECES: &[&str] = &[
        "=",
        " ",
        "\n",
        "\r\n",
        "-",
        "#",
        "nan",
        "inf",
        "-1",
        "1e39",
        "4294967296",
        "99999999999999999999",
        "pointer speed",
        "aim speed when typing",
        "flip aiming",
        "rumble",
        "on",
        "both",
        "in a.exe:",
        "in ",
        ":",
        "top button",
        "share",
        "speak to type",
        "enter",
        "stickiness",
        "jump distance",
        "habits 3",
        "\nright ",
        "\nday ",
        "your words",
        "leave out um and uh",
        "\nprogram ",
        "\noften ",
        "\nnext ",
        "\npushes ",
        "holding",
        "problem",
        "0",
        "\u{feff}",
        "é日",
        "\0",
    ];
    (0..chance.below(60)).map(|_| PIECES[chance.below(PIECES.len())]).collect()
}

const LEARNED: &str = "habits 3
pushes 0.605 1.128 -0.051 -0.009 -0.055 -0.002 0.520 0.177 0.343 13.5
right 4.250
day 20812 319 186
program a1
often 1f 3.500
often 2b 1.000
not 2b 0.500
part 7 2.000
next 0 1f 1.000
next 1f 2b 2.000
";

#[test]
fn damaged_files_and_lines_are_only_refused() {
    let mut chance = Chance::new(3);
    let script = pretend::PadScript::new().wait_ms(40).take();
    let mut read = 0;
    let good = recorder::write(&script.into_iter().map(recorder::Entry::Reading).collect::<Vec<_>>());
    for _ in 0..3_000 {
        let text = garbage(&mut chance);
        let (settings, _) = Choices::from_text(&text, &Choices::default());
        let brain = settings.usual.brain;
        assert!((0.2..=5.0).contains(&brain.pointer_speed) && (0.2..=5.0).contains(&brain.scroll_speed));
        assert_eq!(Choices::from_text(&settings.to_text(), &Choices::default()), (settings, vec![]));

        let mut bytes = good.clone().into_bytes();
        for _ in 0..=chance.below(4) {
            let at = chance.below(bytes.len());
            bytes[at] = b" -.0123456789efxz\n#"[chance.below(19)];
        }
        bytes.truncate(1 + chance.below(good.len() * 2));
        if let Ok(entries) = recorder::read(&String::from_utf8(bytes).unwrap()) {
            assert_eq!(recorder::read(&recorder::write(&entries)).unwrap(), entries);
        }
        assert!(recorder::read(&text).is_err(), "it has no first line");
        let mut learned = LEARNED.as_bytes().to_vec();
        for _ in 0..=chance.below(4) {
            let at = "habits 3".len() + chance.below(learned.len() - "habits 3".len());
            learned[at] = b" -.0123456789efxz\n#"[chance.below(19)];
        }
        for text in [text, String::from_utf8(learned).unwrap()] {
            if let Some(habits) = brain::Habits::from_text(&text) {
                read += 1;
                let kept = habits.to_text();
                assert!(!kept.contains("inf") && !kept.contains("NaN"), "{text}\n{kept}");
                assert_eq!(brain::Habits::from_text(&kept).map(|h| h.to_text()), Some(kept));
            }
        }
    }
    assert!(read > 300, "only {read} of the learned files could still be read");
    for _ in 0..300 {
        let text = garbage(&mut chance);
        let mut let_go = 0;
        let heard = guard::watch(std::io::Cursor::new(text.into_bytes()), |_| let_go += 1).unwrap();
        assert_eq!(heard.ending, guard::Ending::Gone);
        assert!(let_go <= 1);
    }
}
