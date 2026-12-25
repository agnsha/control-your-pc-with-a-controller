//! Which page is on show and what each input does there.
//!
//! No window, no files and no controller library here: everything comes in
//! as an [`Input`] and goes out as an [`Effect`].

mod round;
mod texts;

use crate::settings::Settings;
use brain::Method;
use model::tuning::{motion as motion_tune, trial as tune, typing};
use model::{Button, ButtonSet, PadEvent, PadId, PadInfo, PadRecord, Vec2};
use motion::{HoldStillState, Motion};
use recorder::Entry;
use round::Round;
use screen::{ButtonNames, Menu, MenuRow, Scene, Score, ScoreLine, Table, TableRow};
use std::collections::BTreeMap;
use support::Flip;
use trial::{Row, Tally};
use words::{Guess, Request};

/// Something that happened.
#[derive(Clone, Debug)]
pub enum Input {
    /// News from a controller.
    Pad(PadEvent),
    /// The word guesser answered.
    Guess(Guess),
    /// A step through the pages, from the PC's own keyboard.
    Go(Go),
    /// A click on a menu line.
    Click(usize),
}

/// Moving through pages, the same from a controller or a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

/// Something the rest of the app has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Ask the word guesser, instead of anything asked before.
    Ask(Request),
    /// Add a round to the results file.
    Save(Row),
    /// Remember the settings.
    KeepSettings(Settings),
    /// Start a recording of movements.
    StartRecording,
    /// Add to the recording.
    Record(Entry),
    /// Finish the recording.
    StopRecording,
}

/// Which rounds follow this one.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Run {
    /// One way for a minute.
    Quick,
    /// Today's test, with the ways still to come.
    Daily(Vec<Method>),
}

#[derive(Debug)]
enum Page {
    Menu,
    /// Measuring the gyro's drift.
    HoldStill {
        since_us: Option<u64>,
        again: bool,
    },
    Intro {
        way: Method,
        run: Run,
    },
    Typing(Box<Round>),
    Paused {
        round: Box<Round>,
        lost: bool,
    },
    /// A finished round. `rate` is the wrist question, in today's test only.
    Done {
        row: Row,
        rate: Option<u8>,
        run: Run,
    },
    Table,
}

/// The whole typing test.
#[derive(Debug)]
pub struct Flow {
    pads: BTreeMap<PadId, PadInfo>,
    active: Option<PadId>,
    last_buttons: Option<ButtonSet>,
    stick_was: Option<Go>,
    motion: Motion,
    page: Page,
    focus: usize,
    settings: Settings,
    rows: Vec<Row>,
    today: String,
    kept_in: String,
    seed: u64,
    notice: Option<String>,
    effects: Vec<Effect>,
}

/// One line of the main menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Today,
    Scores,
    Try(Method),
    AimSpeed,
    FlipAiming,
    Person,
    FixDrift,
    SaveMovements,
}

const MENU: [Item; 12] = [
    Item::Today,
    Item::Scores,
    Item::Try(Method::GyroSwipe),
    Item::Try(Method::GyroPress),
    Item::Try(Method::TouchpadSwipe),
    Item::Try(Method::TwoSticks),
    Item::Try(Method::KeyByKey),
    Item::AimSpeed,
    Item::FlipAiming,
    Item::Person,
    Item::FixDrift,
    Item::SaveMovements,
];

/// People the test tells apart.
const MOST_PEOPLE: u32 = 20;

impl Flow {
    /// Starts on the menu. `kept_in` is the folder to name on the scores page,
    /// and `seed` mixes the phrases.
    #[must_use]
    pub fn new(settings: Settings, rows: Vec<Row>, today: String, kept_in: String, seed: u64) -> Self {
        Self {
            pads: BTreeMap::new(),
            active: None,
            last_buttons: None,
            stick_was: None,
            motion: Motion::new(),
            page: Page::Menu,
            focus: 0,
            settings,
            rows,
            today,
            kept_in,
            seed,
            notice: None,
            effects: Vec::new(),
        }
    }

    /// Shows a line on the menu, for something the person should know.
    pub fn notify(&mut self, notice: String) {
        self.notice = Some(notice);
    }

    /// Takes in one thing that happened and returns what has to be done.
    pub fn step(&mut self, input: Input, now_us: u64) -> Vec<Effect> {
        match input {
            Input::Pad(PadEvent::Connected(info)) => self.connected(info),
            Input::Pad(PadEvent::Lost(id)) => self.lost(id),
            // Rounds are short, so the battery is no topic here.
            Input::Pad(PadEvent::Battery { .. }) => {}
            Input::Pad(PadEvent::Trouble(what)) => self.notice = Some(what),
            Input::Pad(PadEvent::Record(record)) => self.reading(&record),
            Input::Guess(guess) => {
                if let Page::Typing(round) = &mut self.page {
                    round.answer(guess, now_us, &mut self.effects);
                }
            }
            Input::Go(go) => self.go(go),
            Input::Click(row) => {
                if matches!(self.page, Page::Menu) && self.pad().is_some() && row < MENU.len() {
                    self.focus = row;
                    self.go(Go::Ok);
                }
            }
        }
        std::mem::take(&mut self.effects)
    }

    fn pad(&self) -> Option<&PadInfo> {
        self.pads.get(&self.active?)
    }

    fn connected(&mut self, info: PadInfo) {
        let id = info.id;
        let gyro = info.abilities.gyro;
        self.pads.insert(id, info);
        if self.active.is_none() {
            self.take_charge(id, gyro);
        }
    }

    fn take_charge(&mut self, id: PadId, gyro: bool) {
        self.active = Some(id);
        self.last_buttons = None;
        self.stick_was = None;
        self.motion = Motion::new();
        if gyro && matches!(self.page, Page::Menu) {
            self.start_hold_still();
        }
    }

    fn lost(&mut self, id: PadId) {
        self.pads.remove(&id);
        if self.active != Some(id) {
            return;
        }
        self.active = None;
        if matches!(self.page, Page::HoldStill { .. }) {
            self.page = Page::Menu;
        }
        self.pause(true);
        if let Some((id, gyro)) = self.pads.values().next().map(|p| (p.id, p.abilities.gyro)) {
            self.take_charge(id, gyro);
        }
    }

    fn reading(&mut self, record: &PadRecord) {
        if self.active != Some(record.pad) {
            // Picking up another pad and pressing something puts it in charge,
            // except in the middle of a round.
            let gyro = self.pads.get(&record.pad).map(|p| p.abilities.gyro);
            if let (Some(gyro), false, Page::Menu) = (gyro, record.buttons == ButtonSet::EMPTY, &self.page) {
                self.take_charge(record.pad, gyro);
            }
            return;
        }
        let moved = record.motion.map_or(Vec2::ZERO, |m| self.motion.step(&m, record.time_us));
        let moved = self.settings.flip.turn(moved);
        let before = self.last_buttons.replace(record.buttons).unwrap_or(record.buttons);
        let pressed = record.buttons.newly_down(before);
        if let Page::Typing(round) = &mut self.page {
            if pressed.has(Button::Right) {
                self.pause(false);
                return;
            }
            if self.settings.save_movements {
                self.effects.push(Effect::Record(Entry::Reading(*record)));
            }
            if let Some(tally) = round.reading(record, moved, &mut self.effects) {
                self.round_done(tally);
            }
            return;
        }
        if let Page::HoldStill { .. } = self.page {
            self.watch_hold_still(record.time_us);
        }
        if let Some(go) = self.steer(record, pressed) {
            self.go(go);
        }
    }

    /// Reads the buttons that move through pages.
    fn steer(&mut self, record: &PadRecord, pressed: ButtonSet) -> Option<Go> {
        for (button, go) in [
            (Button::Bottom, Go::Ok),
            (Button::Right, Go::Back),
            (Button::Up, Go::Up),
            (Button::Down, Go::Down),
            (Button::DpadLeft, Go::Left),
            (Button::DpadRight, Go::Right),
        ] {
            if pressed.has(button) {
                return Some(go);
            }
        }
        let stick = record.left_stick;
        let tilted = if stick.length() < typing::HOP_STICK {
            None
        } else if stick.x.abs() > stick.y.abs() {
            Some(if stick.x < 0.0 { Go::Left } else { Go::Right })
        } else {
            Some(if stick.y < 0.0 { Go::Up } else { Go::Down })
        };
        let was = std::mem::replace(&mut self.stick_was, tilted);
        if was.is_none() { tilted } else { None }
    }

    fn start_hold_still(&mut self) {
        self.motion.hold_still();
        self.page = Page::HoldStill { since_us: None, again: false };
    }

    fn watch_hold_still(&mut self, now_us: u64) {
        match self.motion.hold_still_state() {
            HoldStillState::Done | HoldStillState::Idle => self.page = Page::Menu,
            HoldStillState::Moved => {
                self.motion.hold_still();
                self.page = Page::HoldStill { since_us: Some(now_us), again: true };
            }
            HoldStillState::Measuring => {
                if let Page::HoldStill { since_us, .. } = &mut self.page {
                    since_us.get_or_insert(now_us);
                }
            }
        }
    }

    fn go(&mut self, go: Go) {
        // Leaves a harmless page behind while the old one is taken apart.
        match (std::mem::replace(&mut self.page, Page::Menu), go) {
            (Page::Menu, _) if self.pad().is_none() => {}
            (Page::Menu, Go::Up) => self.focus = self.focus.checked_sub(1).unwrap_or(MENU.len() - 1),
            (Page::Menu, Go::Down) => self.focus = (self.focus + 1) % MENU.len(),
            (Page::Menu, Go::Left) => self.adjust(-1),
            (Page::Menu, Go::Right) => self.adjust(1),
            (Page::Menu, Go::Ok) => self.choose(),
            (Page::Intro { way, run }, Go::Ok) => self.start_round(way, run),
            (Page::Paused { round, .. }, Go::Ok) if self.can(round.way()) => {
                let mut round = round;
                round.go_on(&mut self.effects);
                self.page = Page::Typing(round);
            }
            (Page::Paused { .. }, Go::Back) => self.effects.push(Effect::StopRecording),
            (Page::Done { row, rate, run }, Go::Ok) => self.leave_score(row, rate, run),
            (Page::Done { row, rate: Some(rate), run }, Go::Left | Go::Right) => {
                let rate = if go == Go::Left { rate.saturating_sub(1).max(1) } else { (rate + 1).min(5) };
                self.page = Page::Done { row, rate: Some(rate), run };
            }
            (Page::Typing(round), Go::Back) => {
                self.page = Page::Typing(round);
                self.pause(false);
            }
            (Page::Table | Page::HoldStill { .. } | Page::Intro { .. }, Go::Back) | (Page::Table, Go::Ok) => {
            }
            (page, _) => self.page = page,
        }
    }

    fn can(&self, way: Method) -> bool {
        self.pad().is_some_and(|pad| trial::works_on(way, pad.abilities))
    }

    fn pause(&mut self, lost: bool) {
        self.page = match std::mem::replace(&mut self.page, Page::Menu) {
            Page::Typing(mut round) => {
                round.interrupt();
                Page::Paused { round, lost }
            }
            page @ (Page::Menu
            | Page::HoldStill { .. }
            | Page::Intro { .. }
            | Page::Paused { .. }
            | Page::Done { .. }
            | Page::Table) => page,
        };
    }

    fn adjust(&mut self, by: i32) {
        let shift = |value: u32, last: u32| value.saturating_add_signed(by).min(last);
        match MENU.get(self.focus) {
            Some(Item::AimSpeed) => {
                let last = typing::DEGREES_PER_KEY.len() as u32 - 1;
                self.settings.aim_speed = shift(self.settings.aim_speed, last);
            }
            Some(Item::FlipAiming) => {
                let all = Flip::ALL;
                let now = all.iter().position(|f| *f == self.settings.flip).unwrap_or(0) as i32;
                let next = (now + by).rem_euclid(all.len() as i32) as usize;
                self.settings.flip = all.get(next).copied().unwrap_or_default();
            }
            Some(Item::Person) => self.settings.person = shift(self.settings.person, MOST_PEOPLE).max(1),
            Some(Item::SaveMovements) => self.settings.save_movements = !self.settings.save_movements,
            Some(Item::Today | Item::Scores | Item::Try(_) | Item::FixDrift) | None => return,
        }
        self.effects.push(Effect::KeepSettings(self.settings));
    }

    fn choose(&mut self) {
        self.notice = None;
        match MENU.get(self.focus) {
            Some(Item::Today) => {
                let mut left = self.left_today();
                if left.is_empty() {
                    self.page = Page::Table;
                } else {
                    let way = left.remove(0);
                    self.page = Page::Intro { way, run: Run::Daily(left) };
                }
            }
            Some(Item::Scores) => self.page = Page::Table,
            Some(Item::Try(way)) => {
                if self.can(*way) {
                    self.page = Page::Intro { way: *way, run: Run::Quick };
                } else {
                    self.notice = Some(texts::missing(*way).to_owned());
                }
            }
            Some(Item::FixDrift) => {
                if self.pad().is_some_and(|p| p.abilities.gyro) {
                    self.start_hold_still();
                } else {
                    self.notice = Some("This controller has no tilt sensor.".to_owned());
                }
            }
            Some(Item::AimSpeed | Item::FlipAiming | Item::Person | Item::SaveMovements) => self.adjust(1),
            None => {}
        }
    }

    fn day(&self) -> u32 {
        trial::day_for(&self.rows, self.settings.person, &self.today)
    }

    /// Today's ways that this person has not typed long enough with yet.
    fn left_today(&self) -> Vec<Method> {
        let Some(pad) = self.pad() else { return Vec::new() };
        let mut ways = trial::daily_order(pad.abilities, self.settings.person, self.day());
        ways.retain(|way| {
            let done: f32 = self
                .rows
                .iter()
                .filter(|r| r.person == self.settings.person && r.date == self.today && r.way == *way)
                .map(|r| r.seconds)
                .sum();
            done < tune::DAILY_SECONDS as f32
        });
        ways
    }

    fn start_round(&mut self, way: Method, run: Run) {
        let seconds = match run {
            Run::Quick => tune::QUICK_SECONDS,
            Run::Daily(_) => tune::DAILY_SECONDS,
        };
        // Every round gets phrases of its own, on any day and for anyone.
        self.seed = self.seed.wrapping_add(0x9E37_79B9);
        if self.settings.save_movements {
            self.effects.push(Effect::StartRecording);
        }
        let round =
            Round::new(way, run, seconds, self.settings.aim_speed as usize, self.seed, &mut self.effects);
        self.page = Page::Typing(Box::new(round));
    }

    fn round_done(&mut self, tally: Tally) {
        self.effects.push(Effect::StopRecording);
        let Page::Typing(round) = std::mem::replace(&mut self.page, Page::Menu) else { return };
        let controller = self.pad().map_or_else(String::new, |p| p.name.clone());
        let row = Row::new(&self.today, self.settings.person, self.day(), round.way(), &tally, &controller);
        let rate = matches!(round.run(), Run::Daily(_)).then_some(1);
        self.page = Page::Done { row, rate, run: round.run().clone() };
    }

    fn leave_score(&mut self, mut row: Row, rate: Option<u8>, run: Run) {
        row.tiredness = rate;
        self.effects.push(Effect::Save(row.clone()));
        self.rows.push(row);
        match run {
            Run::Quick => self.page = Page::Menu,
            Run::Daily(mut left) => {
                left.retain(|way| self.can(*way));
                self.page = if left.is_empty() {
                    Page::Table
                } else {
                    Page::Intro { way: left.remove(0), run: Run::Daily(left) }
                };
            }
        }
    }

    fn names(&self) -> ButtonNames {
        ButtonNames(self.pad().map_or(model::PadFamily::DualShock4, |p| p.family))
    }

    /// The page as it looks now.
    #[must_use]
    pub fn scene(&self, now_us: u64) -> Scene {
        let names = self.names();
        match &self.page {
            Page::Menu if self.pad().is_none() => Scene::Message(texts::connect(self.notice.as_deref())),
            Page::Menu => Scene::Menu(self.menu(names)),
            Page::HoldStill { since_us, again } => {
                let done = since_us.map_or(0.0, |since| {
                    now_us.saturating_sub(since) as f32 / 1_000_000.0 / motion_tune::HOLD_STILL_TIME
                });
                Scene::Message(texts::hold_still(*again, done, names))
            }
            Page::Intro { way, run } => {
                let left = if let Run::Daily(left) = run { Some(left.len()) } else { None };
                Scene::Message(texts::intro(*way, left, names))
            }
            Page::Typing(round) => Scene::Typing(Box::new(round.page(names, now_us))),
            Page::Paused { round, lost } => {
                let ready = self.can(round.way());
                Scene::Message(texts::paused(*lost && !ready, names))
            }
            Page::Done { row, rate, .. } => Scene::Score(score(row, *rate, names)),
            Page::Table => Scene::Table(self.table(names)),
        }
    }

    fn menu(&self, names: ButtonNames) -> Menu {
        let rows = MENU.iter().map(|item| self.menu_row(*item)).collect();
        Menu {
            title: "Controller typing test".into(),
            subtitle: self.pad().map_or_else(String::new, texts::about_pad),
            rows,
            focus: self.focus,
            hint: format!(
                "{}: choose     Left and Right: change a setting     Arrow keys and Enter work too",
                names.of(Button::Bottom)
            ),
            notice: self.notice.clone(),
        }
    }

    fn menu_row(&self, item: Item) -> MenuRow {
        let row = |label: &str, detail: &str| MenuRow {
            label: label.into(),
            detail: detail.into(),
            enabled: true,
            ..MenuRow::default()
        };
        match item {
            Item::Today => {
                let left = self.left_today().len();
                let detail = if left == 0 {
                    format!("Day {} is done. Come back tomorrow.", self.day())
                } else {
                    let minutes = (left as u32 * tune::DAILY_SECONDS).div_ceil(60);
                    format!(
                        "Day {} of {}: {left} ways to type, about {minutes} minutes",
                        self.day(),
                        tune::DAYS
                    )
                };
                row("Today's test", &detail)
            }
            Item::Scores => row("Scores", "How the ways compare so far"),
            Item::Try(way) => MenuRow {
                heading: (way == Method::GyroSwipe).then(|| "TRY ONE WAY FOR A MINUTE".into()),
                enabled: self.can(way),
                ..row(
                    trial::name(way),
                    if self.can(way) { texts::in_short(way) } else { texts::missing(way) },
                )
            },
            Item::AimSpeed => MenuRow {
                heading: Some("SETTINGS".into()),
                value: Some(format!("{} of {}", self.settings.aim_speed + 1, typing::DEGREES_PER_KEY.len())),
                ..row("Aim speed", "Higher means less tilting")
            },
            Item::FlipAiming => MenuRow {
                value: Some(self.settings.flip.name().to_owned()),
                ..row("Flip aiming", "If the pointer goes the wrong way when you tilt")
            },
            Item::Person => MenuRow {
                value: Some(format!("Person {}", self.settings.person)),
                ..row("Who is typing", "Give each friend their own number")
            },
            Item::FixDrift => row("Fix a pointer that creeps", "Put the controller down and choose this"),
            Item::SaveMovements => MenuRow {
                value: Some(if self.settings.save_movements { "On" } else { "Off" }.into()),
                ..row("Save my movements", "Off unless you want to help improve the guessing")
            },
        }
    }

    fn table(&self, names: ButtonNames) -> Table {
        let standings = trial::standings(&self.rows, self.settings.person);
        let rows = standings
            .iter()
            .map(|s| TableRow {
                name: trial::name(s.way).into(),
                speed: s.words_per_minute,
                detail: if s.day > 1 {
                    format!("{:.1} wrong in 100, first day {:.1}", s.left_wrong, s.first_day_speed)
                } else {
                    format!("{:.1} wrong in 100", s.left_wrong)
                },
            })
            .collect();
        Table {
            title: format!("Scores for person {}", self.settings.person),
            verdict: texts::verdict(trial::verdict(&standings), standings.is_empty()),
            rows,
            mark: tune::PASS_SPEED,
            hint: format!("{}: back     All rounds are in {}", names.of(Button::Right), self.kept_in),
        }
    }
}

fn score(row: &Row, rate: Option<u8>, names: ButtonNames) -> Score {
    let line = |label: &str, value: String| ScoreLine { label: label.into(), value };
    let keep = names.of(Button::Bottom);
    Score {
        title: trial::name(row.way).into(),
        speed: row.words_per_minute,
        lines: vec![
            line("Letters left wrong", format!("{:.1} in 100", row.left_wrong)),
            line("Letters fixed on the way", format!("{:.1} in 100", row.fixed)),
            line("Phrases", row.phrases.to_string()),
        ],
        rate,
        hint: if rate.is_some() {
            format!("Left and Right: answer     {keep}: save and go on")
        } else {
            format!("{keep}: save and go back")
        },
    }
}

#[cfg(test)]
mod tests;
