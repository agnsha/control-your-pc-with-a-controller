//! Measures how often a flick picks the thing that was meant, how often the
//! next click is guessed, and how often the pointer slips off.
//!
//! The people and the screens are made up. Each person has their own idea of
//! how hard to push for a distance, their own slant and their own shakiness,
//! drawn without looking at what this version expects. That says which version
//! is better, but not what a real thumb will get.

use super::*;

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
            hardest: dice.between(0.25, 0.9),
            lightest: dice.between(0.025, 0.06),
            bend: (dice.between(0.6, 1.6), dice.between(0.6, 1.6)),
            // Two in three push less far for something near. The others always
            // push to the rim, and only faster or slower.
            tilt: (
                if dice.share() < 0.67 { dice.between(0.4, 0.8) } else { dice.between(0.9, 0.98) },
                dice.between(0.95, 1.0),
            ),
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

struct Run<'a> {
    lock: LockOn,
    habits: Habits,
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
        let (lock, habits) = (&mut self.lock, &mut self.habits);
        let steer = lock.step(stick, self.time_us, 0.004, &desk, &self.wishes, habits, 1.0, true);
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
        self.lock.clicked(self.pointer, self.time_us, &desk, &mut self.habits);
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
    /// Tries and right first flicks for things nearer than 150 pixels, nearer
    /// than 500, and further.
    far: [(u32, u32); 3],
}

/// One person going from thing to thing on every screen. Counts only the
/// tries after `warm_up`.
fn score(warm_up: u32, counted: u32, regular: bool) -> Vec<(&'static str, Score)> {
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
            let mut run = run_of(screen, screen.size.middle());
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
                let far = wanted.area.middle().distance(from) * 1920.0 / screen.size.size().x;
                let far = usize::from(far >= 150.0) + usize::from(far >= 500.0);
                while flicks < 6 && !wanted.area.contains(run.pointer) {
                    let way = eye(wanted, run.pointer, &mut dice) - run.pointer;
                    for stick in person.flick(way, screen.size.size().x, &mut dice) {
                        run.feed(stick);
                    }
                    flicks += 1;
                    if count {
                        let right = u32::from(flicks == 1 && smallest_is(screen, run.pointer, wanted));
                        score.first += right;
                        score.far[far].1 += right;
                        score.second += u32::from(flicks <= 2 && wanted.area.contains(run.pointer));
                    }
                    // The eye needs a moment to see where it went.
                    run.time_us += 250_000;
                }
                if count {
                    score.tries += 1;
                    score.far[far].0 += 1;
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
        far: std::array::from_fn(|i| (a.far[i].0 + b.far[i].0, a.far[i].1 + b.far[i].1)),
    })
}

fn show(name: &str, all: &[(&'static str, Score)]) -> f32 {
    let of = |s: &Score| 100.0 * s.first as f32 / s.tries as f32;
    let each: Vec<String> = all.iter().map(|(n, s)| format!("{n} {:.0}", of(s))).collect();
    let total = sum(all);
    println!(
        "{name}: first flick {:.1} % (near, middle and far {:.0?}), within two {:.1} %, {:.2} flicks each, {} swipes in {} ({})",
        of(&total),
        total.far.map(|(tries, first)| 100.0 * first as f32 / tries.max(1) as f32),
        100.0 * total.second as f32 / total.tries as f32,
        total.flicks as f32 / total.tries as f32,
        total.swipes,
        total.tries,
        each.join(", ")
    );
    of(&total)
}

#[test]
fn it_picks_the_meant_thing_and_more_often_once_it_knows_somebody() {
    let nothing = score(0, 40, false);
    let new = show("nothing known", &nothing);
    show("after 20 clicks in usual places", &score(20, 40, true));
    let known = show("after 60 clicks in no order", &score(60, 40, false));
    let everything = score(60, 40, true);
    let usual = show("after 60 clicks in usual places", &everything);
    println!("version 0.3.0: 19.8 with nothing known, 51.2 after 60 clicks in usual places; 1.0: 18.8, 61.7");
    assert!(new > 18.3, "nothing is known yet, and it is no worse: {new}");
    // Version 1.0 had 14 and 26 with these people.
    let near = |all: &[(&str, Score)]| sum(all).far[0];
    let share = |(tries, first): (u32, u32)| 100.0 * first as f32 / tries as f32;
    assert!(share(near(&nothing)) > 28.0 && share(near(&everything)) > 55.0, "near things");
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
    /// They have favourites, but no order.
    no_order: bool,
    /// Another script takes over after this many clicks.
    changes_at: Option<u32>,
    step: usize,
    /// The screen in front, and how far it is scrolled.
    on: usize,
    by: f32,
    /// Things tell their names, so they are known again after scrolling.
    named: bool,
}

impl Day {
    fn new(kind: usize, screens: &[Screen], dice: &mut Dice) -> Self {
        let script = Self::script(kind, screens, dice);
        Self {
            no_order: kind == 3,
            step: 0,
            on: script[0].0,
            by: 0.0,
            named: false,
            script,
            keeps_to_it: [0.8, 0.45, 0.8, 0.8, 0.8][kind],
            parts: std::array::from_fn(|_| {
                Vec2::new(dice.between(200.0, 1_700.0), dice.between(80.0, 950.0))
            }),
            changes_at: (kind == 2).then_some(48),
        }
    }

    /// What they see and click next. `None` when the pointer is on it already.
    fn next(
        &mut self,
        click: u32,
        screens: &[Screen],
        pointer: Vec2,
        dice: &mut Dice,
    ) -> Option<(Screen, Target)> {
        if self.changes_at == Some(click) {
            self.script = Self::script(2, screens, dice);
        }
        let (screen, thing) = if dice.share() < self.keeps_to_it {
            self.step += 1;
            if self.no_order {
                self.step = (dice.share().powi(2) * self.script.len() as f32) as usize;
            }
            self.script[self.step % self.script.len()]
        } else {
            let targets = &screens[self.on].targets;
            let part = self.parts[dice.below(3)];
            // The nearest of a few, to a place they like.
            let few = (0..4).map(|_| dice.below(targets.len()));
            let few = few.filter(|i| targets[*i].kind != TargetKind::Scroll);
            let far = |i: &usize| targets[*i].area.middle().distance(part);
            (self.on, few.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(1))
        };
        // Another program, or another page now and then.
        if screen != self.on || dice.share() < 0.2 {
            self.on = screen;
            self.by = if dice.share() < 0.5 { 0.0 } else { dice.between(30.0, 900.0).round() };
        }
        let mut shown =
            Screen { targets: scrolled(&screens[self.on], self.by, self.named), ..screens[self.on] };
        targets::judge_looks(&mut shown.targets);
        let wanted = shown.targets[thing];
        (wanted.kind != TargetKind::Scroll && !wanted.area.contains(pointer)).then_some((shown, wanted))
    }

    fn script(kind: usize, screens: &[Screen], dice: &mut Dice) -> Vec<(usize, usize)> {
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
        let each = if kind == 4 { 1 } else { 4 };
        (0..12).map(|i| on(i / each, dice)).collect()
    }
}

/// Links and rows of a page are somewhere else after scrolling or on another
/// page. What is around the page stays.
fn scrolled(screen: &Screen, by: f32, named: bool) -> Vec<Target> {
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
        let mark = if named { t.mark } else { Target::new(area, t.kind).mark };
        Target { area, mark, ..*t }
    });
    targets.collect()
}

/// Clicks that each point of a day is measured with.
const COUNTED: u32 = 12;

/// Shares of first flicks that were right, at some points of a day. `seeds`
/// chooses the people.
fn day_with(seeds: std::ops::Range<u64>, at: &[u32], kinds: &[usize], named: bool) -> Vec<f32> {
    let screens = screens();
    let (mut right, mut all) = (vec![0_u32; at.len()], vec![0_u32; at.len()]);
    for seed in seeds {
        for kind in kinds {
            let mut dice = Dice((seed * 7 + *kind as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let person = Person::new(&mut dice);
            let mut day = Day { named, ..Day::new(*kind, &screens, &mut dice) };
            let (mut lock, mut habits) = (LockOn::default(), Habits::default());
            let (mut pointer, mut time_us) = (Vec2::new(960.0, 540.0), 1_000_000);
            let last = at.iter().max().unwrap_or(&0) + COUNTED;
            for click in 0..last {
                let Some((shown, wanted)) = day.next(click, &screens, pointer, &mut dice) else { continue };
                let mut run = Run { lock, habits, time_us, ..run_of(&shown, pointer) };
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
                (lock, habits, pointer, time_us) = (run.lock, run.habits, run.pointer, run.time_us);
                // The app is closed and opened again in between.
                if click % 40 == 39 {
                    (lock, habits) = (LockOn::default(), Habits::from_text(&habits.to_text()).unwrap());
                }
            }
        }
    }
    right.into_iter().zip(all).map(|(right, all)| 100.0 * right as f32 / all.max(1) as f32).collect()
}

/// Something that says how likely each thing is, and learns from clicks.
trait Guesser: Default {
    fn guess(&self, desk: &Desk<'_>) -> Vec<f32>;
    fn learn(&mut self, desk: &Desk<'_>, target: &Target);
    fn shows(&self) -> bool {
        true
    }
}

impl Guesser for Habits {
    fn guess(&self, desk: &Desk<'_>) -> Vec<f32> {
        self.likely(desk)
    }
    fn learn(&mut self, desk: &Desk<'_>, target: &Target) {
        self.clicked(desk, target);
    }
    fn shows(&self) -> bool {
        self.is_worth_showing()
    }
}

/// How version 1.0 guessed, to compare with: it counted clicks, and what came
/// after the last one in the same program.
#[derive(Default)]
struct Counting {
    /// Program, what it is about (0 a part, 1 a thing, 2 what comes next),
    /// what was clicked before, and the thing.
    times: std::collections::BTreeMap<(u64, u8, u64, u64), f32>,
    last: (u64, u64),
}

impl Counting {
    /// The kinds, how many clicks each needs, and how it fades.
    fn rows(&self, program: u64) -> [(u8, u64, f32, f32); 3] {
        let last = if self.last.0 == program { self.last.1 } else { 0 };
        [(0, 0, 25.0, 0.985), (1, 0, 6.0, 0.985), (2, last, 1.5, 0.85)]
    }

    fn name(kind: u8, target: &Target, screen: Area) -> u64 {
        if kind == 0 { crate::habits::part_of(target.area, screen).into() } else { target.mark }
    }
}

impl Guesser for Counting {
    fn guess(&self, desk: &Desk<'_>) -> Vec<f32> {
        let mut share: Vec<f32> =
            desk.targets.iter().map(|t| (t.likely.clamp(-3.0, 3.0) * 0.35).exp()).collect();
        let whole: f32 = share.iter().sum();
        share.iter_mut().for_each(|p| *p /= whole);
        for (kind, before, need, _) in self.rows(desk.program) {
            let names: Vec<u64> = desk.targets.iter().map(|t| Self::name(kind, t, desk.screen)).collect();
            let count = |name: &u64| {
                let crowd = if kind == 0 { names.iter().filter(|n| *n == name).count() } else { 1 };
                self.times.get(&(desk.program, kind, before, *name)).map_or(0.0, |n| n / crowd as f32)
            };
            let counts: Vec<f32> = names.iter().map(count).collect();
            let all: f32 = counts.iter().sum();
            if all > 0.0 {
                share.iter_mut().zip(counts).for_each(|(p, n)| *p = (n + need * *p) / (all + need));
            }
        }
        share.into_iter().map(f32::ln).collect()
    }

    fn learn(&mut self, desk: &Desk<'_>, target: &Target) {
        for (kind, before, _, fades) in self.rows(desk.program) {
            if kind == 2 && before == target.mark {
                continue;
            }
            let row = (desk.program, kind, before, 0)..=(desk.program, kind, before, u64::MAX);
            self.times.range_mut(row).for_each(|(_, n)| *n *= fades);
            let name = Self::name(kind, target, desk.screen);
            *self.times.entry((desk.program, kind, before, name)).or_default() += 1.0;
        }
        self.last = (desk.program, target.mark);
    }
}

/// How well the next click was guessed, before the stick moved.
#[derive(Clone, Copy, Debug, Default)]
struct Guessed {
    clicks: u32,
    first: u32,
    among_three: u32,
    /// The best guess was at least as sure as asked for, and was right.
    shown: u32,
    shown_right: u32,
    /// Sum of the logarithms of how unlikely the clicks were thought to be.
    surprise: f32,
}

impl Guessed {
    /// Takes in one click, with what was thought about it before.
    fn add(&mut self, likely: &[f32], desk: &Desk<'_>, wanted: &Target, sure: f32) {
        // Nobody wants to go where they are.
        let mut order: Vec<(f32, &Target)> = likely.iter().copied().zip(desk.targets).collect();
        order.retain(|(_, t)| !t.area.contains(desk.pointer) && t.kind != TargetKind::Scroll);
        let whole: f32 = order.iter().map(|(p, _)| p.exp()).sum();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let is = |(_, t): &(f32, &Target)| *t == wanted;
        self.clicks += 1;
        self.first += u32::from(order.first().is_some_and(is));
        self.among_three += u32::from(order.iter().take(3).any(is));
        if order.first().is_some_and(|(p, _)| p.exp() / whole >= sure) {
            self.shown += 1;
            self.shown_right += u32::from(order.first().is_some_and(is));
        }
        self.surprise -= order.iter().find(|o| is(o)).map_or(-20.0, |(p, _)| p - whole.ln());
    }

    fn join(&mut self, more: &Self) {
        self.clicks += more.clicks;
        self.first += more.first;
        self.among_three += more.among_three;
        self.shown += more.shown;
        self.shown_right += more.shown_right;
        self.surprise += more.surprise;
    }

    fn in_words(&self) -> String {
        let of = |a: u32, b: u32| 100.0 * a as f32 / b.max(1) as f32;
        format!(
            "{:2.0} {:2.0} ({:2.0}, {:2.0})",
            of(self.first, self.clicks),
            of(self.among_three, self.clicks),
            of(self.shown, self.clicks),
            of(self.shown_right, self.shown),
        )
    }
}

/// The same days as in [`day_with`], but only the clicks. Something is shown
/// when it is as `sure` as this.
fn guess_days<G: Guesser>(
    seeds: std::ops::Range<u64>,
    kinds: &[usize],
    named: bool,
    sure: f32,
) -> Vec<Guessed> {
    let screens = screens();
    let mut all = vec![Guessed::default(); MINUTES.len()];
    for seed in seeds {
        for kind in kinds {
            let mut dice = Dice((seed * 7 + *kind as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let mut day = Day { named, ..Day::new(*kind, &screens, &mut dice) };
            let (mut guesser, mut pointer) = (G::default(), Vec2::new(960.0, 540.0));
            for click in 0..MINUTES[3] + COUNTED {
                let Some((shown, wanted)) = day.next(click, &screens, pointer, &mut dice) else { continue };
                let desk =
                    Desk { pointer, screen: shown.size, targets: &shown.targets, program: shown.program };
                for (all, from) in all.iter_mut().zip(MINUTES) {
                    if (from..from + COUNTED).contains(&click) {
                        let sure = if guesser.shows() { sure } else { 2.0 };
                        all.add(&guesser.guess(&desk), &desk, &wanted, sure);
                    }
                }
                guesser.learn(&desk, &wanted);
                pointer = wanted.area.middle();
            }
        }
    }
    all
}

/// Eight clicks a minute is a calm pace: 0, 2, 5 and 10 minutes.
const MINUTES: [u32; 4] = [0, 16, 40, 80];

const PEOPLE: [&str; 5] = [
    "keeps to a routine",
    "roams about",
    "changes the routine",
    "has favourites, no order",
    "two programs in turn",
];

/// For trying numbers: `cargo test --release -p brain tune -- --ignored --nocapture`.
#[test]
#[ignore = "only for trying numbers"]
fn tune_on_other_people() {
    let mut whole = Guessed::default();
    for named in [false, true] {
        for (kind, name) in PEOPLE.into_iter().enumerate() {
            let guessed = guess_days::<Habits>(1..121, &[kind], named, habit::SHOWN_FROM);
            let words: Vec<String> = guessed.iter().map(Guessed::in_words).collect();
            guessed.iter().for_each(|g| whole.join(g));
            println!("{name}, names {named}: {}", words.join(" | "));
            println!("    flicks {:.1?}", day_with(1..121, &MINUTES, &[kind], named));
        }
    }
    println!("all of them: {}, surprise {:.3}", whole.in_words(), whole.surprise / whole.clicks as f32);
}

#[test]
fn ten_minutes_of_use_teach_it_where_somebody_goes() {
    println!("first flicks that are right, in percent, after 0, 2, 5 and 10 minutes, for unknown people");
    for (name, kinds, old, before) in [
        ("keeps to a routine", &[0][..], [21, 34, 44, 52], [19, 55, 62, 61]),
        ("roams about", &[1], [22, 23, 27, 31], [21, 22, 33, 38]),
        ("changes the routine after 6 minutes", &[2], [20, 34, 35, 43], [22, 54, 46, 56]),
        ("all of them", &[0, 1, 2], [21, 30, 36, 42], [21, 43, 47, 52]),
    ] {
        let now = day_with(1_001..1_121, &MINUTES, kinds, false);
        let named = day_with(1_001..1_121, &MINUTES, kinds, true);
        println!(
            "{name}: version 0.3.0 {old:?}, 1.0 {before:?}, now {now:.0?}, where things have names {named:.0?}"
        );
        // Two runs of about a thousand flicks differ by up to 4 by chance.
        let no_worse = now.iter().zip(before).all(|(now, before)| *now > before as f32 - 4.5);
        assert!(no_worse && now[3] > now[0] + 14.0 && named[3] > now[3], "{name}: {now:?} {named:?}");
    }
}

#[test]
fn the_next_click_is_guessed_better_than_by_counting_and_shown_only_when_sure() {
    println!("next clicks guessed, in percent, after 0, 2, 5 and 10 minutes, for people never seen before:");
    println!("the first guess, among the first three (guesses shown, and right when shown)");
    let mut shown = vec![Guessed::default(); MINUTES.len()];
    for named in [false, true] {
        println!(
            "{}",
            if named { "where things have names" } else { "where scrolling makes them new things" }
        );
        for (kind, name) in PEOPLE.into_iter().enumerate() {
            let old = guess_days::<Counting>(1_001..1_121, &[kind], named, habit::SHOWN_FROM);
            let new = guess_days::<Habits>(1_001..1_121, &[kind], named, habit::SHOWN_FROM);
            for (all, g) in shown.iter_mut().zip(&new) {
                all.join(g);
            }
            let words = |all: &[Guessed]| all.iter().map(Guessed::in_words).collect::<Vec<_>>().join(" | ");
            println!("{name:>24}, 1.0: {}\n{:>24}, now: {}", words(&old), "", words(&new));
            let first = |all: &[Guessed]| all.iter().skip(1).map(|g| g.first).sum::<u32>();
            assert!(first(&new) * 100 >= first(&old) * 97, "{name}: no worse for anybody");
        }
    }
    let words: Vec<String> = shown.iter().map(Guessed::in_words).collect();
    println!("{:>29}: {}", "all of them, now", words.join(" | "));
    for all in &shown[2..] {
        assert!(all.shown_right * 100 >= all.shown * 70, "{all:?}");
    }
}

/// What somebody's file says about one program: things and how often each was
/// clicked, and the same after each other thing.
#[derive(Default)]
struct Steps {
    often: Vec<(u64, f32)>,
    next: std::collections::BTreeMap<u64, Vec<(u64, f32)>>,
}

impl Steps {
    /// One of these, as often as it was counted, or none. With few clicks and
    /// many different ones, something new is likely.
    fn one_of(counts: &[(u64, f32)], dice: &mut Dice) -> Option<u64> {
        let all: f32 = counts.iter().map(|(_, n)| n).sum();
        let mut at = dice.share() * (all + counts.len() as f32);
        counts.iter().find_map(|(mark, n)| {
            at -= n;
            (at < 0.0).then_some(*mark)
        })
    }
}

/// People made from the file of a real one: with that hand, and with steps
/// drawn from what followed what, on made-up screens. The real clicks are not
/// played again, because the file has no order of them, so this is a
/// simulation too.
///
/// `HABITS_FILE=... cargo test --release -p brain people_made -- --ignored --nocapture`
#[test]
#[ignore = "needs a file of somebody"]
fn people_made_from_a_real_file() {
    let text = std::fs::read_to_string(std::env::var("HABITS_FILE").unwrap()).unwrap();
    let mut programs = std::collections::BTreeMap::<u64, Steps>::new();
    let mut program = 0;
    for line in text.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let mark = |i: usize| u64::from_str_radix(words[i], 16).unwrap();
        match words[0] {
            "program" => program = mark(1),
            "often" => programs.entry(program).or_default().often.push((mark(1), words[2].parse().unwrap())),
            "next" => {
                let next = &mut programs.entry(program).or_default().next;
                next.entry(mark(1)).or_default().push((mark(2), words[3].parse().unwrap()));
            }
            _ => {}
        }
    }
    programs.remove(&habit::OWN_BEFORE);
    let clicks = |p: &Steps| p.often.iter().map(|(_, n)| n).sum::<f32>();
    let shares: Vec<(u64, f32)> = programs.iter().map(|(name, p)| (*name, clicks(p))).collect();
    let hand = text.lines().find(|line| line.starts_with("pushes")).unwrap();
    let hand = Habits::from_text(&format!("habits 2\n{hand}\n")).unwrap();
    let comes_in: f32 = programs.values().filter_map(|p| p.next.get(&0)).flatten().map(|(_, n)| n).sum();
    let changes = comes_in / shares.iter().map(|(_, n)| n).sum::<f32>();
    println!("{} programs, {:.0} clicks remembered", shares.len(), shares.iter().map(|s| s.1).sum::<f32>());

    let whole = Area::new(0.0, 0.0, 1_920.0, 1_080.0);
    let mut guessed = [[Guessed::default(); 4]; 2];
    let (mut flicks, mut right) = ([0_u32; 4], [[0_u32; 4]; 2]);
    for seed in 1..=200_u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        // Each program has its things somewhere in a grid, and others beside them.
        let screens: std::collections::BTreeMap<u64, Vec<Target>> = programs
            .iter()
            .map(|(name, steps)| {
                let mut cells: Vec<usize> = (0..12 * 16).collect();
                let mut marks: Vec<u64> = steps.often.iter().map(|(mark, _)| *mark).collect();
                marks.extend(steps.next.values().flatten().map(|(mark, _)| *mark));
                marks.sort_unstable();
                marks.dedup();
                marks.extend((0..60).map(|i| name ^ (i + 1)));
                let place = |mark| {
                    let cell = cells.swap_remove(dice.below(cells.len()));
                    let (x, y) = ((cell % 12) as f32 * 160.0, (cell / 12) as f32 * 67.0);
                    let area = Area::new(x + 10.0, y + 10.0, x + 110.0, y + 44.0);
                    Target { mark, ..Target::new(area, TargetKind::Click) }
                };
                (*name, marks.into_iter().map(place).collect())
            })
            .collect();
        let (mut old, mut new) = (Counting::default(), hand.clone());
        let (mut pointer, mut program, mut last) = (whole.middle(), 0, 0);
        for click in 0..MINUTES[3] + COUNTED {
            if program == 0 || dice.share() < changes {
                let other = Steps::one_of(&shares, &mut dice).unwrap_or(shares[dice.below(shares.len())].0);
                (program, last) = (other, if other == program { last } else { 0 });
            }
            let (steps, targets) = (&programs[&program], &screens[&program]);
            let wanted = steps.next.get(&last).and_then(|row| Steps::one_of(row, &mut dice));
            let wanted = wanted.or_else(|| Steps::one_of(&steps.often, &mut dice));
            let wanted = wanted.and_then(|mark| targets.iter().find(|t| t.mark == mark));
            let wanted = wanted.unwrap_or(&targets[dice.below(targets.len())]);
            if wanted.area.contains(pointer) {
                continue;
            }
            let desk = Desk { pointer, screen: whole, targets, program };
            let likely = [old.guess(&desk), new.guess(&desk)];
            // The hand of the file: as far off as it was, after what is known about it.
            let way = eye(wanted, pointer, &mut dice) - pointer;
            let far = way.length() * (dice.bell() * hand.off().y).exp();
            let asks = |share: f32| meant::reach(share, &desk, &Preferences::default()) * hand.stretch(share);
            let flick = meant::Flick {
                from: pointer,
                toward: crate::habits::turned(way * (1.0 / way.length()), dice.bell() * hand.off().x),
                reach: far.clamp(asks(0.0), asks(1.0)),
            };
            for (i, from) in MINUTES.into_iter().enumerate() {
                if (from..from + COUNTED).contains(&click) {
                    flicks[i] += 1;
                    for (who, likely) in likely.iter().enumerate() {
                        let sure = if who == 1 && !new.shows() { 2.0 } else { habit::SHOWN_FROM };
                        guessed[who][i].add(likely, &desk, wanted, sure);
                        let hit = meant::pick(&flick, &[], &desk, likely, hand.off());
                        right[who][i] += u32::from(hit == Some(*wanted));
                    }
                }
            }
            old.learn(&desk, wanted);
            new.clicked(&desk, wanted);
            (pointer, last) = (wanted.area.middle(), wanted.mark);
        }
    }
    println!(
        "after 0, 2, 5 and 10 minutes: first guess, among three (shown, right when shown); first flicks"
    );
    for (name, (guessed, right)) in ["1.0", "now"].into_iter().zip(guessed.iter().zip(right)) {
        let words: Vec<String> = guessed.iter().map(Guessed::in_words).collect();
        let right: Vec<f32> =
            right.iter().zip(flicks).map(|(r, all)| 100.0 * *r as f32 / all as f32).collect();
        println!("{name}: {}; {right:.1?}", words.join(" | "));
    }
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

fn run_of(screen: &Screen, pointer: Vec2) -> Run<'_> {
    let (lock, habits, wishes) = (LockOn::default(), Habits::default(), Preferences::default());
    Run { lock, habits, wishes, screen, pointer, time_us: 1_000_000, swipes: 0 }
}

/// How many pixels a push goes, on a page full of things.
#[test]
fn small_pushes_go_a_small_way() {
    let screen = &screens()[1];
    let mut table = Vec::new();
    for (most, ms) in [
        (0.3, 180.0),
        (0.5, 180.0),
        (0.7, 180.0),
        (0.3, 300.0),
        (0.5, 300.0),
        (0.7, 300.0),
        (0.85, 300.0),
        (1.0, 300.0),
        (1.0, 1_000.0),
    ] {
        let mut dice = Dice(9);
        let mut all: Vec<f32> = (0..200)
            .map(|_| {
                let from = Vec2::new(dice.between(500.0, 1_400.0), dice.between(250.0, 850.0));
                let mut run = run_of(screen, from);
                let angle = dice.between(0.0, std::f32::consts::TAU);
                let rise = dice.between(35.0, 80.0);
                steered(most, rise, ms, angle, &mut dice).into_iter().for_each(|s| run.feed(s));
                run.pointer.distance(from)
            })
            .collect();
        all.sort_by(f32::total_cmp);
        println!("pushed {most} for {ms} ms: {:.0} pixels, one in ten over {:.0}", all[100], all[180]);
        table.push((all[100], all[180]));
    }
    assert!(table[0].0 < 6.0 && table[1].1 < 30.0 && table[2].1 < 75.0, "{table:?}");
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
    let (mut tries, mut settled, mut most_px) = (0, 0, 0.0_f32);
    for _ in 0..600 {
        let screen = &screens[(dice.share() * screens.len() as f32) as usize];
        let empty = Screen { targets: Vec::new(), ..*screen };
        let from = Vec2::new(dice.between(100.0, 1_800.0), dice.between(100.0, 1_000.0));
        let (most, rise, hold) =
            (dice.between(0.15, 0.95), dice.between(25.0, 160.0), dice.between(20.0, 900.0));
        // Out and back at once is a flick and not steering.
        if most >= tune::FLICK_TILT && rise + hold < 260.0 {
            continue;
        }
        tries += 1;
        let push = steered(most, rise, hold, dice.between(0.0, std::f32::consts::TAU), &mut dice);
        let mut plain = run_of(&empty, from);
        let mut full = run_of(screen, from);
        full.wishes.magnet = 0.0;
        let mut usual = run_of(screen, from);
        for (i, stick) in push.iter().enumerate() {
            for run in [&mut plain, &mut full, &mut usual] {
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
    }
    println!(
        "of {tries} pushes that were no flick, {settled} took the last {most_px:.0} pixels or less by itself"
    );
    assert!(most_px <= 17.0 && tries > 500);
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
        let mut run = run_of(screen, screen.size.middle());
        run.wishes.swipes = true;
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
        let desk = Desk { targets: &targets, screen, program: i % 70, pointer: screen.middle() };
        habits.clicked(&desk, &targets[dice.below(400)]);
    }
    let desk = Desk { targets: &targets, screen, program: 7, pointer: screen.middle() };
    let flick = crate::meant::Flick { from: screen.middle(), toward: Vec2::new(1.0, 0.0), reach: 400.0 };
    let start = std::time::Instant::now();
    for _ in 0..200 {
        std::hint::black_box(crate::meant::pick(&flick, &[], &desk, &habits.likely(&desk), habits.off()));
    }
    let each = start.elapsed() / 200;
    let start = std::time::Instant::now();
    for target in &targets[..200] {
        habits.clicked(&desk, target);
    }
    println!("learning from one click: {:?}", start.elapsed() / 200);
    let kept = habits.to_text().len();
    println!("one guess among 400 things: {each:?}; the file after 60000 clicks: {} KB", kept / 1024);
    assert!(each.as_micros() < 1_000, "{each:?}");
    assert!(kept < 1_500_000);
}
