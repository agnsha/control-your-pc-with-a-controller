//! Measures how often a flick picks the thing that was meant, and how often
//! the pointer slips off, for this version and the one before.
//!
//! The people and the screens are made up. Each person has their own idea of
//! how hard to push for a distance, their own slant and their own shakiness,
//! drawn without looking at what either version expects. That says which one
//! is better, but not what a real thumb will get.

use super::*;
use before::LockOn as Old;

const STEP_US: u64 = 4_000;

/// Numbers that look like dice and are the same every time.
#[derive(Clone)]
struct Dice(u64);

impl Dice {
    fn share(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / 16_777_216.0
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.share()
    }

    /// Around zero, mostly within one.
    fn bell(&mut self) -> f32 {
        (0..12).map(|_| self.share()).sum::<f32>() - 6.0
    }
}

struct Screen {
    name: &'static str,
    program: u64,
    size: Area,
    targets: Vec<Target>,
}

fn screens() -> Vec<Screen> {
    let (w, h) = (1920.0, 1080.0);
    let whole = Area::new(0.0, 0.0, w, h);
    let click =
        |x: f32, y: f32, w: f32, h: f32| Target::new(Area::new(x, y, x + w, y + h), TargetKind::Click);
    let taskbar = || {
        let mut all = vec![click(600.0, 1036.0, 44.0, 40.0), click(650.0, 1036.0, 200.0, 40.0)];
        all.extend((0..8).map(|i| click(860.0 + i as f32 * 48.0, 1036.0, 44.0, 40.0)));
        all.extend([click(1700.0, 1036.0, 70.0, 40.0), click(1780.0, 1036.0, 110.0, 40.0)]);
        all.iter_mut().for_each(|t| t.in_front = false);
        all
    };
    let scroll = |x: f32, y: f32, w: f32, h: f32| Target { kind: TargetKind::Scroll, ..click(x, y, w, h) };
    let title = || (0..3).map(|i| click(1782.0 + i as f32 * 46.0, 0.0, 46.0, 34.0));

    let mut browser: Vec<Target> = (0..6).map(|i| click(10.0 + i as f32 * 230.0, 4.0, 224.0, 32.0)).collect();
    browser.extend((0..6).map(|i| click(206.0 + i as f32 * 230.0, 10.0, 20.0, 20.0)));
    browser.extend(title());
    browser.extend((0..3).map(|i| click(10.0 + i as f32 * 40.0, 42.0, 34.0, 34.0)));
    browser.push(Target { kind: TargetKind::Text, ..click(140.0, 42.0, 1500.0, 34.0) });
    browser.extend((0..5).map(|i| click(1660.0 + i as f32 * 48.0, 42.0, 34.0, 34.0)));
    browser.push(scroll(0.0, 82.0, w, 950.0));
    browser.push(click(40.0, 100.0, 120.0, 30.0));
    browser.push(Target { kind: TargetKind::Text, ..click(300.0, 100.0, 600.0, 36.0) });
    browser.extend((0..7).map(|i| click(300.0 + i as f32 * 90.0, 160.0, 70.0, 22.0)));
    browser
        .extend((0..8).map(|i| click(300.0, 220.0 + i as f32 * 100.0, 420.0 + (i % 3) as f32 * 60.0, 26.0)));
    browser.extend((0..6).map(|i| click(1200.0, 260.0 + i as f32 * 44.0, 320.0, 30.0)));

    let mut files = vec![scroll(0.0, 140.0, 260.0, 890.0), scroll(270.0, 140.0, 1650.0, 890.0)];
    files.extend(title());
    files.extend((0..12).map(|i| click(20.0 + i as f32 * 60.0, 44.0, 44.0, 36.0)));
    files.push(Target { kind: TargetKind::Text, ..click(160.0, 92.0, 1200.0, 32.0) });
    files.extend((0..18).map(|i| click(10.0, 150.0 + i as f32 * 34.0, 240.0, 32.0)));
    files.extend(
        (0..40)
            .map(|i| click(300.0 + (i % 10) as f32 * 158.0, 160.0 + (i / 10) as f32 * 150.0, 130.0, 130.0)),
    );

    let mut settings: Vec<Target> =
        (0..11).map(|i| click(20.0, 180.0 + i as f32 * 48.0, 380.0, 42.0)).collect();
    settings.extend(title());
    settings.push(scroll(430.0, 90.0, 1460.0, 930.0));
    settings.extend((0..10).map(|i| click(450.0, 140.0 + i as f32 * 82.0, 1400.0, 74.0)));
    settings.extend((0..5).map(|i| click(1770.0, 160.0 + i as f32 * 164.0, 44.0, 24.0)));

    let mut dialog = vec![
        Target { kind: TargetKind::Text, ..click(700.0, 420.0, 520.0, 32.0) },
        click(700.0, 480.0, 220.0, 24.0),
        click(700.0, 520.0, 220.0, 24.0),
        click(900.0, 600.0, 100.0, 32.0),
        click(1010.0, 600.0, 100.0, 32.0),
        click(1120.0, 600.0, 100.0, 32.0),
        click(1190.0, 340.0, 40.0, 30.0),
    ];
    let behind: Vec<Target> = files
        .iter()
        .filter(|t| !Area::new(680.0, 330.0, 1240.0, 650.0).contains(t.area.middle()))
        .map(|t| Target { in_front: false, ..*t })
        .collect();
    dialog.extend(behind);

    let mut video = vec![click(60.0, 130.0, 1280.0, 720.0), scroll(0.0, 82.0, w, 950.0)];
    video.extend((0..4).map(|i| click(76.0 + i as f32 * 52.0, 806.0, 40.0, 36.0)));
    video.extend((0..5).map(|i| click(1080.0 + i as f32 * 50.0, 806.0, 40.0, 36.0)));
    video.push(click(76.0, 792.0, 1250.0, 8.0));
    video.extend((0..8).map(|i| click(1370.0, 130.0 + i as f32 * 110.0, 500.0, 94.0)));
    video.extend((0..5).map(|i| click(800.0 + i as f32 * 108.0, 880.0, 100.0, 36.0)));

    [("web page", browser), ("folder", files), ("settings", settings), ("dialog", dialog), ("video", video)]
        .into_iter()
        .zip(1..)
        .map(|((name, mut targets), program)| {
            targets.extend(taskbar());
            Screen { name, program, size: whole, targets }
        })
        .collect()
}

/// How somebody pushes a stick.
#[derive(Clone)]
struct Person {
    /// Distance, as a share of the screen, for which they push hardest.
    hardest: f32,
    /// The same for their lightest push.
    lightest: f32,
    /// How hard and how fast grow with the distance.
    bend: (f32, f32),
    tilt: (f32, f32),
    rise_ms: (f32, f32),
    slant: [f32; 4],
    angle_noise: f32,
    noise: f32,
}

impl Person {
    fn new(dice: &mut Dice) -> Self {
        Self {
            hardest: dice.between(0.35, 0.9),
            lightest: dice.between(0.025, 0.06),
            bend: (dice.between(0.6, 1.6), dice.between(0.6, 1.6)),
            tilt: (dice.between(0.62, 0.85), dice.between(0.94, 1.0)),
            rise_ms: (dice.between(90.0, 170.0), dice.between(18.0, 40.0)),
            slant: std::array::from_fn(|_| dice.bell() * 0.08),
            angle_noise: dice.between(0.05, 0.12),
            noise: dice.between(0.05, 0.16),
        }
    }

    /// The stick, reading by reading, for a flick along `way`.
    fn flick(&self, way: Vec2, width: f32, dice: &mut Dice) -> Vec<Vec2> {
        let far = (way.length() / width).max(0.001);
        let effort = ((far / self.lightest).ln() / (self.hardest / self.lightest).ln()).clamp(0.0, 1.0);
        let effort = (effort + dice.bell() * self.noise).clamp(0.0, 1.0);
        let tilt = self.tilt.0 + (self.tilt.1 - self.tilt.0) * effort.powf(self.bend.0);
        let rise = self.rise_ms.0 * (self.rise_ms.1 / self.rise_ms.0).powf(effort.powf(self.bend.1));
        let rise = rise * (dice.bell() * 0.12).exp();
        let quarter = match (way.x.abs() >= way.y.abs(), way.x >= 0.0, way.y >= 0.0) {
            (true, true, _) => 0,
            (false, _, true) => 1,
            (true, false, _) => 2,
            (false, _, false) => 3,
        };
        let toward = crate::habits::turned(
            way * (1.0 / way.length()),
            self.slant[quarter] + dice.bell() * self.angle_noise,
        );
        let hold = dice.between(20.0, 90.0);
        let back = dice.between(35.0, 70.0);
        // A smooth rise, as hands move, starting somewhere between readings.
        let smooth = |x: f32| x * x * x * (10.0 - 15.0 * x + 6.0 * x * x);
        let mut ms = dice.between(0.0, 4.0);
        let mut all = Vec::new();
        while ms < rise + hold + back + 160.0 {
            let share = if ms < rise {
                smooth(ms / rise)
            } else if ms < rise + hold {
                1.0
            } else {
                1.0 - smooth(((ms - rise - hold) / back).min(1.0))
            };
            // The controller sends whole steps of 1/127.
            let step = |v: f32| (v * 127.0).round() / 127.0;
            let at = toward * (tilt * share);
            all.push(Vec2::new(step(at.x), step(at.y)));
            ms += STEP_US as f32 / 1_000.0;
        }
        all
    }
}

/// Either version, behind the same face.
enum Engine {
    Old(Box<Old>),
    New(Box<(LockOn, Habits)>),
}

struct Run<'a> {
    engine: Engine,
    wishes: Preferences,
    screen: &'a Screen,
    pointer: Vec2,
    time_us: u64,
    swipes: u32,
}

impl Run<'_> {
    fn feed(&mut self, stick: Vec2) {
        self.time_us += STEP_US;
        let desk = Desk {
            pointer: self.pointer,
            screen: self.screen.size,
            targets: &self.screen.targets,
            program: self.screen.program,
        };
        let steer = match &mut self.engine {
            Engine::Old(lock) => lock.step(stick, self.time_us, 0.004, &desk, 1.0, true),
            Engine::New(new) => {
                let (lock, habits) = &mut **new;
                lock.step(stick, self.time_us, 0.004, &desk, &self.wishes, habits, 1.0, true)
            }
        };
        match steer {
            Some(Steer::To(at) | Steer::Landed(at)) => self.pointer = at,
            Some(Steer::By(by)) => self.pointer = self.screen.size.keep_inside(self.pointer + by),
            Some(Steer::Swipe(..)) => self.swipes += 1,
            None => {}
        }
    }

    fn click(&mut self) {
        if let Engine::New(new) = &mut self.engine {
            let (lock, habits) = &mut **new;
            let desk = Desk {
                pointer: self.pointer,
                screen: self.screen.size,
                targets: &self.screen.targets,
                program: self.screen.program,
            };
            lock.clicked(self.pointer, self.time_us, &desk, habits);
        }
        self.time_us += 1_500_000;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Score {
    tries: u32,
    first: u32,
    second: u32,
    flicks: u32,
    swipes: u32,
}

/// One person going from thing to thing on every screen. Counts only the
/// tries after `warm_up`.
fn score(
    new: bool,
    wishes: Preferences,
    warm_up: u32,
    counted: u32,
    regular: bool,
) -> Vec<(&'static str, Score)> {
    let screens = screens();
    let mut all: Vec<(&'static str, Score)> = screens.iter().map(|s| (s.name, Score::default())).collect();
    // Other people than those the numbers in `tuning` were tried on.
    for seed in 1_001..=1_060_u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let person = Person::new(&mut dice);
        for (screen, (_, score)) in screens.iter().zip(&mut all) {
            let useful: Vec<&Target> =
                screen.targets.iter().filter(|t| t.kind != TargetKind::Scroll).collect();
            // Some things are used far more than others, in a usual order.
            let favourites: Vec<usize> =
                (0..8).map(|_| (dice.share() * useful.len() as f32) as usize).collect();
            let engine = if new { Engine::New(Box::default()) } else { Engine::Old(Box::default()) };
            let mut run =
                Run { engine, wishes, screen, pointer: screen.size.middle(), time_us: 1_000_000, swipes: 0 };
            let mut place = 0;
            for turn in 0..warm_up + counted {
                let from = run.pointer;
                let wanted = loop {
                    let habit = regular && dice.share() < 0.7;
                    place = if habit { place + 1 } else { (dice.share() * 8.0) as usize };
                    let i = if habit {
                        favourites[place % 8]
                    } else {
                        (dice.share() * useful.len() as f32) as usize
                    };
                    let target = useful[i.min(useful.len() - 1)];
                    if !target.area.contains(from) {
                        break target;
                    }
                };
                let count = turn >= warm_up;
                let mut flicks = 0;
                while flicks < 6 && !wanted.area.contains(run.pointer) {
                    let way = eye(wanted, run.pointer, &mut dice) - run.pointer;
                    for stick in person.flick(way, screen.size.size().x, &mut dice) {
                        run.feed(stick);
                    }
                    flicks += 1;
                    if count {
                        score.first += u32::from(flicks == 1 && smallest_is(screen, run.pointer, wanted));
                        score.second += u32::from(flicks <= 2 && wanted.area.contains(run.pointer));
                    }
                    // The eye needs a moment to see where it went.
                    run.time_us += 250_000;
                }
                if count {
                    score.tries += 1;
                    score.flicks += flicks;
                }
                if !wanted.area.contains(run.pointer) {
                    run.pointer = wanted.area.middle();
                }
                run.click();
            }
            score.swipes += run.swipes;
        }
    }
    all
}

/// The part of a thing somebody looks at: anywhere between its middle and
/// its nearest edge.
fn eye(wanted: &Target, from: Vec2, dice: &mut Dice) -> Vec2 {
    let near = wanted.area.keep_inside(from);
    wanted.area.middle().lerp(near, dice.between(0.0, 0.8))
}

fn smallest_is(screen: &Screen, at: Vec2, wanted: &Target) -> bool {
    wanted.area.contains(at)
        && !screen.targets.iter().any(|t| {
            let smaller = |a: Vec2, b: Vec2| a.x * a.y < b.x * b.y;
            t.kind != TargetKind::Scroll && t.area.contains(at) && smaller(t.area.size(), wanted.area.size())
        })
}

fn sum(all: &[(&'static str, Score)]) -> Score {
    all.iter().fold(Score::default(), |a, (_, b)| Score {
        tries: a.tries + b.tries,
        first: a.first + b.first,
        second: a.second + b.second,
        flicks: a.flicks + b.flicks,
        swipes: a.swipes + b.swipes,
    })
}

fn show(name: &str, all: &[(&'static str, Score)]) -> f32 {
    let of = |s: &Score| 100.0 * s.first as f32 / s.tries as f32;
    let each: Vec<String> = all.iter().map(|(n, s)| format!("{n} {:.0}", of(s))).collect();
    let total = sum(all);
    println!(
        "{name}: first flick {:.1} %, within two {:.1} %, {:.2} flicks each, {} swipes in {} ({})",
        of(&total),
        100.0 * total.second as f32 / total.tries as f32,
        total.flicks as f32 / total.tries as f32,
        total.swipes,
        total.tries,
        each.join(", ")
    );
    of(&total)
}

#[test]
fn it_picks_the_meant_thing_more_often_than_before() {
    let wishes = Preferences::default();
    let old = show("before", &score(false, wishes, 0, 40, false));
    let new = show("now", &score(true, wishes, 0, 40, false));
    show("now, after 20 clicks in usual places", &score(true, wishes, 20, 40, true));
    let known = show("now, after 60 clicks in no order", &score(true, wishes, 60, 40, false));
    show("before, usual places", &score(false, wishes, 60, 40, true));
    let usual = show("now, after 60 clicks in usual places", &score(true, wishes, 60, 40, true));
    assert!(new > old + 4.0, "{old} {new}");
    assert!(known > new - 2.0, "clicks in no order must not teach it wrong things");
    assert!(usual > known + 15.0);
}

/// The thumb rests on the stick while another finger presses.
#[test]
fn it_slips_off_far_less_than_before() {
    let screens = screens();
    let mut slips = [0_u32; 2];
    let mut tries = 0;
    let mut dice = Dice(77);
    for _ in 0..400 {
        let screen = &screens[(dice.share() * screens.len() as f32) as usize];
        let on = &screen.targets[(dice.share() * screen.targets.len() as f32) as usize];
        if on.kind == TargetKind::Scroll {
            continue;
        }
        tries += 1;
        let most = dice.between(0.2, 0.6);
        let ms = dice.between(120.0, 600.0);
        let angle = dice.between(0.0, std::f32::consts::TAU);
        for (engine, slips) in
            [Engine::Old(Box::default()), Engine::New(Box::default())].into_iter().zip(&mut slips)
        {
            let pointer = on.area.middle();
            let mut run = Run {
                engine,
                wishes: Preferences::default(),
                screen,
                pointer,
                time_us: 1_000_000,
                swipes: 0,
            };
            let steps = (ms / 4.0) as u32;
            for i in 0..=steps {
                let share = (std::f32::consts::PI * i as f32 / steps as f32).sin();
                run.feed(crate::habits::turned(Vec2::new(most * share, 0.0), angle));
            }
            (0..60).for_each(|_| run.feed(Vec2::ZERO));
            *slips += u32::from(!on.area.contains(run.pointer));
        }
    }
    let [old, new] = slips;
    println!("small unmeant pushes that left the button: {old} before, {new} now, of {tries}");
    assert!(new * 5 < old);
}

/// Very fast flicks on purpose, and ordinary ones that look like them.
/// Everybody's thumb has its own speed. "As fast as they can" is somewhat
/// faster than how they push for the far side of the screen.
#[test]
fn very_fast_flicks_are_told_from_long_jumps() {
    let screen = &screens()[0];
    let mut dice = Dice(5);
    let (mut meant, mut mistaken, mut ordinary) = (0, 0, 0);
    for _ in 0..150 {
        let mut person = Person::new(&mut dice);
        person.rise_ms.1 = dice.between(24.0, 60.0);
        let mut rushed = person.clone();
        rushed.rise_ms.0 = person.rise_ms.1 * dice.between(0.55, 0.75);
        rushed.rise_ms.1 = rushed.rise_ms.0;
        rushed.tilt = (1.0, 1.0);
        let mut run = Run {
            engine: Engine::New(Box::default()),
            wishes: Preferences::default(),
            screen,
            pointer: screen.size.middle(),
            time_us: 1_000_000,
            swipes: 0,
        };
        for turn in 0..90 {
            run.pointer = screen.size.middle();
            run.time_us += 2_000_000;
            let up = Vec2::new(0.0, if dice.share() < 0.5 { -1.0 } else { 1.0 });
            let before = run.swipes;
            let on_purpose = turn % 6 == 5;
            let flick = if on_purpose {
                rushed.flick(up * 400.0, 1_920.0, &mut dice)
            } else {
                let way = crate::habits::turned(up * dice.between(60.0, 1_000.0), dice.between(-3.0, 3.0));
                person.flick(way, 1_920.0, &mut dice)
            };
            flick.into_iter().for_each(|s| run.feed(s));
            // The first ones are for getting to know each other.
            if turn >= 30 {
                let seen = run.swipes - before;
                if on_purpose {
                    meant += seen;
                } else {
                    (mistaken, ordinary) = (mistaken + seen, ordinary + 1);
                }
            }
        }
    }
    println!(
        "very fast flicks: {meant} of 1500 seen, {mistaken} of {ordinary} ordinary ones mistaken for one"
    );
    assert!(meant > 1_100 && mistaken * 100 < ordinary * 3, "{meant} {mistaken}");
}
