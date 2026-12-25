//! Measures how often a flick picks the thing that was meant, and how often
//! the pointer slips off, for this version and the one before.
//!
//! The people and the screens are made up. Each person has their own idea of
//! how hard to push for a distance, their own slant and their own shakiness,
//! drawn without looking at what either version expects. That says which one
//! is better, but not what a real thumb will get.

use super::*;
use before::{LockOn as Old, Preferences as OldWishes, habits::Habits as OldHabits};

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

    fn below(&mut self, count: usize) -> usize {
        ((self.share() * count as f32) as usize).min(count - 1)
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
            tilt: (dice.between(0.9, 0.98), dice.between(0.97, 1.0)),
            rise_ms: (dice.between(48.0, 95.0), dice.between(14.0, 34.0)),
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
        let back = dice.between(22.0, 50.0);
        let swing = dice.between(0.0, 0.35);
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
                let after = (ms - rise - hold) / back;
                // The spring takes it back, past the middle and to rest.
                1.0 - smooth(after.min(1.0))
                    - swing * (((after - 0.8) / 1.4).clamp(0.0, 1.0) * std::f32::consts::PI).sin()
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
    Old(Box<(Old, OldHabits)>),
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
            Engine::Old(old) => {
                let (lock, habits) = &mut **old;
                let wishes = OldWishes { swipes: self.wishes.swipes, ..OldWishes::default() };
                let steer = lock.step(stick, self.time_us, 0.004, &desk, &wishes, habits, 1.0, true);
                steer.map(|steer| match steer {
                    before::Steer::To(at) => Steer::To(at),
                    before::Steer::Landed(at) => Steer::Landed(at),
                    before::Steer::By(by) => Steer::By(by),
                    before::Steer::Swipe(up, speed) => Steer::Swipe(up, speed),
                })
            }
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
        let desk = Desk {
            pointer: self.pointer,
            screen: self.screen.size,
            targets: &self.screen.targets,
            program: self.screen.program,
        };
        match &mut self.engine {
            Engine::New(new) => new.0.clicked(self.pointer, self.time_us, &desk, &mut new.1),
            Engine::Old(old) => old.0.clicked(self.pointer, self.time_us, &desk, &mut old.1),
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
fn it_picks_the_meant_thing_as_often_as_before_and_more_often_once_it_knows_somebody() {
    let wishes = Preferences::default();
    let old = show("before", &score(false, wishes, 0, 40, false));
    let new = show("now", &score(true, wishes, 0, 40, false));
    show("now, after 20 clicks in usual places", &score(true, wishes, 20, 40, true));
    let known = show("now, after 60 clicks in no order", &score(true, wishes, 60, 40, false));
    show("before, usual places", &score(false, wishes, 60, 40, true));
    let usual = show("now, after 60 clicks in usual places", &score(true, wishes, 60, 40, true));
    assert!(new > old - 1.5, "nothing is known yet, and it is no worse: {old} {new}");
    assert!(known > new - 2.0, "clicks in no order must not teach it wrong things");
    assert!(usual > known + 15.0);
}

/// What somebody does all day, in steps: a screen, and a thing on it.
struct Day {
    /// Steps that come again and again, in this order.
    script: Vec<(usize, usize)>,
    /// How often they follow it. The rest of the time they go anywhere, more
    /// often than not to one of their favourite parts of a page.
    keeps_to_it: f32,
    parts: [Vec2; 3],
    /// Another script takes over after this many clicks.
    changes_at: Option<u32>,
}

impl Day {
    fn new(kind: usize, screens: &[Screen], dice: &mut Dice) -> Self {
        Self {
            script: Self::script(screens, dice),
            keeps_to_it: [0.8, 0.45, 0.8][kind],
            parts: std::array::from_fn(|_| {
                Vec2::new(dice.between(200.0, 1_700.0), dice.between(80.0, 950.0))
            }),
            changes_at: (kind == 2).then_some(48),
        }
    }

    fn script(screens: &[Screen], dice: &mut Dice) -> Vec<(usize, usize)> {
        let some: Vec<usize> = (0..2).map(|_| dice.below(screens.len())).collect();
        let on = |i: usize, dice: &mut Dice| {
            let targets = &screens[some[i % 2]].targets;
            loop {
                let at = dice.below(targets.len());
                if targets[at].kind != TargetKind::Scroll {
                    return (some[i % 2], at);
                }
            }
        };
        // Four things in one program, then four in the other.
        (0..12).map(|i| on(i / 4, dice)).collect()
    }
}

/// Links and rows of a page are somewhere else after scrolling or on another
/// page. What is around the page stays.
fn scrolled(screen: &Screen, by: f32) -> Vec<Target> {
    let page = screen.targets.iter().find(|t| t.kind == TargetKind::Scroll).map(|t| t.area);
    let moves = |t: &Target| t.kind == TargetKind::Click && page.is_some_and(|p| p.contains(t.area.middle()));
    let targets = screen.targets.iter().map(|t| {
        if !moves(t) {
            return *t;
        }
        let page = page.unwrap_or_default();
        let high = page.size().y;
        let y = (t.area.min.y - page.min.y + by).rem_euclid(high) + page.min.y;
        let size = t.area.size();
        let area = Area::new(t.area.min.x, y, t.area.max.x, y + size.y);
        Target { in_front: t.in_front, likely: t.likely, ..Target::new(area, t.kind) }
    });
    targets.collect()
}

/// Shares of first flicks that were right, at some points of a day. `seeds`
/// chooses the people.
fn day_with(new: bool, seeds: std::ops::Range<u64>, at: &[u32], kinds: &[usize]) -> Vec<f32> {
    const COUNTED: u32 = 12;
    let screens = screens();
    let (mut right, mut all) = (vec![0_u32; at.len()], vec![0_u32; at.len()]);
    for seed in seeds {
        for kind in kinds {
            let mut dice = Dice((seed * 7 + *kind as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let person = Person::new(&mut dice);
            let mut day = Day::new(*kind, &screens, &mut dice);
            let mut engine = if new { Engine::New(Box::default()) } else { Engine::Old(Box::default()) };
            let (mut pointer, mut time_us, mut step) = (Vec2::new(960.0, 540.0), 1_000_000, 0);
            let last = at.iter().max().unwrap_or(&0) + COUNTED;
            let (mut on, mut by) = (day.script[0].0, 0.0);
            for click in 0..last {
                if day.changes_at == Some(click) {
                    day.script = Day::script(&screens, &mut dice);
                }
                let follows = dice.share() < day.keeps_to_it;
                let (screen, thing) = if follows {
                    step += 1;
                    day.script[step % day.script.len()]
                } else {
                    let targets = &screens[on].targets;
                    let part = day.parts[dice.below(3)];
                    // The nearest of a few, to a place they like.
                    let few = (0..4).map(|_| dice.below(targets.len()));
                    let few = few.filter(|i| targets[*i].kind != TargetKind::Scroll);
                    let far = |i: &usize| targets[*i].area.middle().distance(part);
                    let thing = few.min_by(|a, b| far(a).total_cmp(&far(b)));
                    (on, thing.unwrap_or(1))
                };
                // Another program, or another page now and then.
                if screen != on || dice.share() < 0.2 {
                    on = screen;
                    by = if dice.share() < 0.5 { 0.0 } else { dice.between(30.0, 900.0).round() };
                }
                let mut shown = Screen { targets: scrolled(&screens[on], by), ..screens[on] };
                targets::judge_looks(&mut shown.targets);
                let wanted = shown.targets[thing];
                if wanted.kind == TargetKind::Scroll || wanted.area.contains(pointer) {
                    continue;
                }
                let mut run = Run {
                    engine,
                    wishes: Preferences::default(),
                    screen: &shown,
                    pointer,
                    time_us,
                    swipes: 0,
                };
                // Near things are steered to, and some others too.
                let far = eye(&wanted, pointer, &mut dice).distance(pointer);
                let flicks = far > 90.0 && dice.share() < 0.75;
                for flick in 0..6 {
                    if !flicks || wanted.area.contains(run.pointer) {
                        break;
                    }
                    let way = eye(&wanted, run.pointer, &mut dice) - run.pointer;
                    let sticks = person.flick(way, 1_920.0, &mut dice);
                    sticks.into_iter().for_each(|stick| run.feed(stick));
                    if flick == 0 {
                        let hit = smallest_is(&shown, run.pointer, &wanted);
                        for (i, from) in at.iter().enumerate() {
                            if (*from..from + COUNTED).contains(&click) {
                                all[i] += 1;
                                right[i] += u32::from(hit);
                            }
                        }
                    }
                    run.time_us += 250_000;
                }
                if !wanted.area.contains(run.pointer) {
                    run.pointer = wanted.area.middle();
                }
                run.click();
                (engine, pointer, time_us) = (run.engine, run.pointer, run.time_us);
                // The app is closed and opened again in between.
                if let (Engine::New(new), true) = (&mut engine, click % 40 == 39) {
                    let again = Habits::from_text(&new.1.to_text()).unwrap();
                    **new = (LockOn::default(), again);
                }
            }
        }
    }
    right.into_iter().zip(all).map(|(right, all)| 100.0 * right as f32 / all.max(1) as f32).collect()
}

/// Eight clicks a minute is a calm pace: 0, 2, 5 and 10 minutes.
const MINUTES: [u32; 4] = [0, 16, 40, 80];

/// For trying numbers: `cargo test -p brain tune -- --ignored --nocapture`.
#[test]
#[ignore = "only for trying numbers"]
fn tune_on_other_people() {
    for (name, kinds) in [("routine", &[0][..]), ("roams", &[1]), ("changes", &[2]), ("all", &[0, 1, 2])] {
        println!("{name}: now {:.1?}", day_with(true, 1..121, &MINUTES, kinds));
    }
}

#[test]
fn ten_minutes_of_use_teach_it_where_somebody_goes() {
    println!(
        "first flicks that are right, in percent, after 0, 2, 5 and 10 minutes, for people never seen before"
    );
    let mut after = Vec::new();
    for (name, kinds) in [
        ("keeps to a routine", &[0][..]),
        ("roams about", &[1]),
        ("changes the routine after 6 minutes", &[2]),
        ("all of them", &[0, 1, 2]),
    ] {
        let old = day_with(false, 1_001..1_121, &MINUTES, kinds);
        let new = day_with(true, 1_001..1_121, &MINUTES, kinds);
        println!("{name}: version 0.3.0 {old:.0?}, now {new:.0?}");
        after.push((old, new));
    }
    let (old, new) = &after[3];
    assert!(new[3] > old[3] + 5.0 && new[3] > new[0] + 20.0, "{old:?} {new:?}");
}

/// One push of the stick that is steered and not flicked: out, held and back,
/// with a hand that trembles, and with the swing past the middle at the end.
fn steered(most: f32, rise_ms: f32, hold_ms: f32, angle: f32, dice: &mut Dice) -> Vec<Vec2> {
    let smooth = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
    let swing = dice.between(0.0, 0.3) * most;
    let (mut ms, mut all) = (0.0, Vec::new());
    while ms < rise_ms + hold_ms + 130.0 {
        let after = (ms - rise_ms - hold_ms) / 40.0;
        let share = if after < 0.0 {
            smooth(ms / rise_ms) * (1.0 + dice.bell() * 0.012)
        } else {
            let back = ((after - 0.8) / 1.4).clamp(0.0, 1.0);
            1.0 - smooth(after) - swing / most * (back * std::f32::consts::PI).sin()
        };
        let step = |v: f32| (v * 127.0).round() / 127.0;
        let at = crate::habits::turned(Vec2::new(most * share, 0.0), angle + dice.bell() * 0.01);
        all.push(Vec2::new(step(at.x), step(at.y)));
        ms += STEP_US as f32 / 1_000.0;
    }
    (0..80).for_each(|_| all.push(Vec2::ZERO));
    all
}

fn run_of(engine: Engine, screen: &Screen, pointer: Vec2) -> Run<'_> {
    Run { engine, wishes: Preferences::default(), screen, pointer, time_us: 1_000_000, swipes: 0 }
}

/// How many pixels a push goes, on a page full of things.
#[test]
fn small_pushes_go_a_small_way() {
    let screen = &screens()[1];
    let mut table = Vec::new();
    for (most, ms) in [
        (0.3, 100.0),
        (0.5, 100.0),
        (0.7, 100.0),
        (0.3, 300.0),
        (0.5, 300.0),
        (0.7, 300.0),
        (0.85, 300.0),
        (1.0, 300.0),
        (1.0, 1_000.0),
    ] {
        let mut dice = Dice(9);
        let far = |old: bool, dice: &mut Dice| {
            let mut all: Vec<f32> = (0..200)
                .map(|_| {
                    let from = Vec2::new(dice.between(500.0, 1_400.0), dice.between(250.0, 850.0));
                    let engine = if old { Engine::Old(Box::default()) } else { Engine::New(Box::default()) };
                    let mut run = run_of(engine, screen, from);
                    let angle = dice.between(0.0, std::f32::consts::TAU);
                    let rise = dice.between(35.0, 80.0);
                    steered(most, rise, ms, angle, dice).into_iter().for_each(|s| run.feed(s));
                    run.pointer.distance(from)
                })
                .collect();
            all.sort_by(f32::total_cmp);
            (all[100], all[180])
        };
        let (old, new) = (far(true, &mut dice), far(false, &mut dice));
        println!(
            "pushed {most} for {ms} ms: {:.0} pixels before (one in ten over {:.0}), {:.0} now ({:.0})",
            old.0, old.1, new.0, new.1
        );
        table.push(new);
    }
    assert!(table[0].0 < 4.0 && table[1].0 < 15.0 && table[2].1 < 45.0, "{table:?}");
    assert!(table[3].0 < 15.0 && table[4].1 < 70.0, "{table:?}");
    assert!((230.0..450.0).contains(&table[7].0), "{table:?}");
    assert!(table[8].0 > 800.0, "a full push that is held crosses the screen: {table:?}");
}

/// With the magnet off there is no difference at all between a screen full of
/// things and an empty one. With the usual magnet the only difference is the
/// last few pixels after letting go.
#[test]
fn a_light_push_is_never_pulled_at() {
    let screens = screens();
    let mut dice = Dice(77);
    let (mut tries, mut old_jumps, mut settled, mut most_px) = (0, 0, 0, 0.0_f32);
    for _ in 0..600 {
        let screen = &screens[(dice.share() * screens.len() as f32) as usize];
        let empty = Screen { targets: Vec::new(), ..*screen };
        let from = Vec2::new(dice.between(100.0, 1_800.0), dice.between(100.0, 1_000.0));
        let (most, rise, hold) =
            (dice.between(0.15, 0.95), dice.between(25.0, 160.0), dice.between(20.0, 900.0));
        // Out and back at once, all the way, is a flick and not a light push.
        if most >= tune::FLICK_TILT - 0.04 && rise + hold < 260.0 {
            continue;
        }
        tries += 1;
        let push = steered(most, rise, hold, dice.between(0.0, std::f32::consts::TAU), &mut dice);
        let mut plain = run_of(Engine::New(Box::default()), &empty, from);
        let mut full = run_of(Engine::New(Box::default()), screen, from);
        full.wishes.magnet = 0.0;
        let mut usual = run_of(Engine::New(Box::default()), screen, from);
        let mut old = run_of(Engine::Old(Box::default()), screen, from);
        let mut old_plain = run_of(Engine::Old(Box::default()), &empty, from);
        for (i, stick) in push.iter().enumerate() {
            for run in [&mut plain, &mut full, &mut usual, &mut old, &mut old_plain] {
                run.feed(*stick);
            }
            assert_eq!(full.pointer, plain.pointer, "reading {i}");
            if *stick != Vec2::ZERO {
                assert_eq!(usual.pointer, plain.pointer, "nothing pulls while the thumb pushes");
            }
        }
        let pulled = usual.pointer.distance(plain.pointer);
        settled += u32::from(pulled > 0.0);
        most_px = most_px.max(pulled);
        old_jumps += u32::from(old.pointer.distance(old_plain.pointer) > 24.0);
    }
    println!(
        "of {tries} pushes that were no flick, things pulled the pointer more than 24 pixels off its way in \
         {old_jumps} before and in 0 now; {settled} times it took the last {most_px:.0} pixels or less by itself"
    );
    assert!(most_px <= 17.0 && old_jumps > tries / 4);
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
            wishes: Preferences { swipes: true, ..Preferences::default() },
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

#[test]
fn a_guess_is_quick_and_what_is_known_stays_small() {
    let mut habits = Habits::default();
    let mut dice = Dice(5);
    let targets: Vec<Target> = (0..400)
        .map(|_| {
            let (x, y) = (dice.between(0.0, 1_800.0), dice.between(0.0, 1_000.0));
            Target::new(Area::new(x, y, x + 90.0, y + 30.0), TargetKind::Click)
        })
        .collect();
    let screen = Area::new(0.0, 0.0, 1_920.0, 1_080.0);
    // Years of use in many programs.
    for i in 0..60_000 {
        habits.clicked(i % 70, &targets[dice.below(400)], screen);
    }
    let desk = Desk { targets: &targets, screen, program: 7, pointer: screen.middle() };
    let flick = crate::meant::Flick { from: screen.middle(), toward: Vec2::new(1.0, 0.0), reach: 400.0 };
    let start = std::time::Instant::now();
    for _ in 0..200 {
        std::hint::black_box(crate::meant::pick(&flick, &[], &desk, &habits));
    }
    let each = start.elapsed() / 200;
    let kept = habits.to_text().len();
    println!("one guess among 400 things: {each:?}; the file after 60000 clicks: {} KB", kept / 1024);
    assert!(each.as_micros() < 2_000, "{each:?}");
    assert!(kept < 1_500_000);
}
