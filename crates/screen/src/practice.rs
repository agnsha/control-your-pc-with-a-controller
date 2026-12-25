//! A game of thirty seconds that trains the aim, and how well the app knows
//! the person by now.

use crate::canvas::Align;
use crate::facts::Facts;
use crate::motion::id;
use crate::theme as t;
use crate::ui::{Kind, Ui};
use crate::window::{LEFT, RIGHT, Window};
use model::{Area, Vec2};

const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Seconds that a round takes.
const ROUND: f64 = 30.0;
const FIELD: Area = Area::new(LEFT, 94.0, RIGHT, 452.0);

/// Where the dots can be, in rows that are a little out of line, so that every
/// way and distance comes up.
const DOTS: [(f32, f32); 14] = [
    (74.0, 66.0),
    (208.0, 48.0),
    (352.0, 82.0),
    (498.0, 50.0),
    (654.0, 74.0),
    (124.0, 178.0),
    (278.0, 164.0),
    (430.0, 190.0),
    (574.0, 158.0),
    (690.0, 200.0),
    (64.0, 288.0),
    (226.0, 280.0),
    (384.0, 296.0),
    (566.0, 284.0),
];

/// The state of a round.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Game {
    /// When it began, while one is on.
    since_s: Option<f64>,
    lit: usize,
    hits: u32,
    /// Clicks beside the lit dot.
    misses: u32,
    dice: u64,
    /// Things meant and reached at the first jump, when the round began.
    before: (u32, u32),
    last: Option<Result>,
    best: u32,
}

/// How a round went.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Result {
    hits: u32,
    /// Share that the first jump reached, when jumps were used.
    first: Option<f32>,
    is_best: bool,
}

impl Game {
    fn next(&mut self) {
        // Any other dot, so that it never stays where it is.
        self.dice = self.dice.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
        let step = 1 + (self.dice >> 40) as usize % (DOTS.len() - 1);
        self.lit = (self.lit + step) % DOTS.len();
    }

    fn start(&mut self, now_s: f64, facts: &Facts) {
        let (best, dice) = (self.best, self.dice ^ now_s.to_bits());
        *self = Self { since_s: Some(now_s), best, dice, before: jumps(facts), ..Self::default() };
        self.next();
    }

    fn end(&mut self, facts: &Facts) {
        let (meant, first) = jumps(facts);
        let (meant, first) = (meant.saturating_sub(self.before.0), first.saturating_sub(self.before.1));
        let first = (meant >= 3).then(|| first as f32 / meant as f32);
        let is_best = self.hits > self.best;
        self.best = self.best.max(self.hits);
        self.last = Some(Result { hits: self.hits, first, is_best });
        self.since_s = None;
    }
}

fn jumps(facts: &Facts) -> (u32, u32) {
    facts.learned.days.last().copied().unwrap_or_default()
}

pub(crate) fn page(w: &mut Window, facts: &Facts) {
    let theme = w.ui.t;
    w.ui.enters("practice", 0, |ui| {
        ui.c.text("Practice", at(LEFT, 50.0), t::TITLE, Align::Left, theme.text);
        let says = "Every hit teaches the app how your thumb moves.";
        ui.c.text(says, at(LEFT, 74.0), t::BODY, Align::Left, theme.soft);
    });
    let now_s = w.ui.m.now_s();
    let left = w.game.since_s.map(|since| ROUND - (now_s - since));
    if left.is_some_and(|left| left <= 0.0) {
        w.game.end(facts);
    }
    let game = &mut w.game;
    w.ui.enters("practice", 1, |ui| {
        ui.card(FIELD);
        match game.since_s {
            Some(since) => round(ui, game, (ROUND - (now_s - since)) as f32),
            None => before(ui, game, facts),
        }
    });
    w.ui.enters("practice", 2, |ui| known(ui, facts, Area::new(LEFT, 466.0, LEFT + 262.0, 662.0)));
    w.ui.enters("practice", 3, |ui| days(ui, facts, Area::new(LEFT + 276.0, 466.0, RIGHT, 662.0)));
}

fn round(ui: &mut Ui, game: &mut Game, left: f32) {
    let theme = ui.t;
    let mut hit = None;
    for (i, (x, y)) in DOTS.into_iter().enumerate() {
        let middle = FIELD.min + at(x, y);
        let lit = i == game.lit;
        let size = 21.0;
        let area = Area { min: middle - at(size, size), max: middle + at(size, size) };
        let touch = ui.touch(id("dot", i), area);
        let on = ui.m.glide(id("dot on", i), f32::from(u8::from(lit)));
        ui.c.dot(middle, 7.0 + on * 14.0, theme.groove.mix(theme.accent, on));
        if lit {
            ui.c.ring(middle, size + 6.0, 2.0, theme.accent.fade(on * 0.35));
        }
        if touch.clicked {
            hit = Some(lit);
        }
    }
    match hit {
        Some(true) => {
            game.hits += 1;
            game.next();
            ui.m.keep_going();
        }
        Some(false) => game.misses += 1,
        None => {}
    }
    let low = FIELD.max.y - 26.0;
    ui.c.text(
        &format!("{}", game.hits),
        at(FIELD.min.x + 24.0, low + 6.0),
        t::TITLE,
        Align::Left,
        theme.text,
    );
    // Time runs out along a line.
    let line = Area::new(FIELD.min.x + 84.0, low - 6.0, FIELD.max.x - 70.0, low - 2.0);
    let share = (left / ROUND as f32).clamp(0.0, 1.0);
    ui.c.fill(line, 2.0, theme.groove);
    ui.c.glide(Area { max: at(line.min.x + line.size().x * share, line.max.y), ..line }, 2.0, theme.accent);
    let says = format!("{} s", left.max(0.0).ceil());
    ui.c.text(&says, at(FIELD.max.x - 24.0, low), t::LABEL, Align::Right, theme.soft);
    ui.m.keep_going();
}

fn before(ui: &mut Ui, game: &mut Game, facts: &Facts) {
    let theme = ui.t;
    let middle = FIELD.middle();
    for (i, (x, y)) in DOTS.into_iter().enumerate() {
        let place = FIELD.min + at(x, y);
        let by = place - middle;
        // Not where the words are.
        if by.x.abs() > 240.0 || by.y.abs() > 90.0 {
            ui.c.dot(place, 7.0, theme.groove.fade(if i % 2 == 0 { 0.6 } else { 0.4 }));
        }
    }
    let (says, under) = match game.last {
        Some(result) => {
            let name = if result.is_best { "Your best so far" } else { "Nice" };
            let first = result.first.map_or(String::new(), |share| {
                format!(" {} in 100 at the first jump.", (share * 100.0).round())
            });
            (format!("{} hits", result.hits), format!("{name}.{first}"))
        }
        None => {
            ("Thirty seconds".to_owned(), "Hit the dot that lights up. Flick to jump, then click.".to_owned())
        }
    };
    ui.c.text(&says, middle + at(0.0, -26.0), t::HUGE, Align::Center, theme.text);
    ui.c.text(&under, middle + at(0.0, 6.0), t::BODY, Align::Center, theme.soft);
    let again = if game.last.is_some() { "Again" } else { "Start" };
    let place = Area::new(middle.x - 62.0, middle.y + 34.0, middle.x + 62.0, middle.y + 74.0);
    if ui.button(id("start", 0), place, Some("play"), again, Kind::Main) {
        game.start(ui.m.now_s(), facts);
        ui.m.keep_going();
    }
}

fn known(ui: &mut Ui, facts: &Facts, area: Area) {
    let theme = ui.t;
    ui.card(area);
    let share = ui.m.glide_from(id("known", 0), 0.0, facts.learned.known);
    let middle = at(area.min.x + 72.0, area.min.y + 84.0);
    ui.c.ring(middle, 42.0, 8.0, theme.groove);
    ui.c.arc(middle, 42.0, 8.0, share, theme.accent);
    ui.c.text(
        &format!("{:.0}", (share * 100.0).max(0.0)),
        middle + at(0.0, 7.0),
        t::HEAD,
        Align::Center,
        theme.text,
    );
    let x = area.min.x + 134.0;
    ui.c.text("Knows you", at(x, area.min.y + 72.0), t::STRONG, Align::Left, theme.text);
    let says = match facts.learned.known {
        known if known < 0.15 => "We just met.",
        known if known < 0.5 => "Getting there.",
        known if known < 0.8 => "Quite well.",
        _ => "Very well.",
    };
    ui.c.text(says, at(x, area.min.y + 92.0), t::SMALL, Align::Left, theme.soft);
    let says = "The more it knows, the more your own clicks decide.";
    ui.c.paragraph(says, area.min + at(22.0, 156.0), t::SMALL, area.size().x - 40.0, Align::Left, theme.soft);
}

/// How often the first jump was right, day by day.
fn days(ui: &mut Ui, facts: &Facts, area: Area) {
    let theme = ui.t;
    ui.card(area);
    ui.c.text("Right at the first jump", area.min + at(22.0, 34.0), t::STRONG, Align::Left, theme.text);
    let days = &facts.learned.days;
    let share = |(meant, first): (u32, u32)| first as f32 / meant.max(1) as f32;
    if days.iter().all(|(meant, _)| *meant == 0) {
        let says = "Play a round, or just use your PC. Each day gets a bar here.";
        ui.c.text(says, area.min + at(22.0, 56.0), t::SMALL, Align::Left, theme.soft);
    } else if let Some(today) = days.last() {
        let says = format!("Today {} in 100, out of {} jumps", (share(*today) * 100.0).round(), today.0);
        ui.c.text(&says, area.min + at(22.0, 56.0), t::SMALL, Align::Left, theme.soft);
    }
    let (count, wide, gap) = (14, 20.0, 12.4);
    let (left, foot, high) = (area.min.x + 24.0, area.max.y - 24.0, 90.0);
    for i in 0..count {
        let x = left + i as f32 * (wide + gap);
        let day = (i + days.len()).checked_sub(count).and_then(|i| days.get(i)).copied();
        ui.c.fill(Area::new(x, foot - 4.0, x + wide, foot), 2.0, theme.groove.fade(0.7));
        let Some(day) = day.filter(|(meant, _)| *meant > 0) else { continue };
        let tall = ui.m.glide_from(id("day", i), 0.0, (share(day) * high).max(6.0));
        let ink = if i + 1 == count { theme.accent } else { theme.accent.fade(0.45) };
        ui.c.glide(Area::new(x, foot - tall, x + wide, foot), 5.0, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lit_dot_always_moves_and_every_dot_gets_its_turn() {
        let mut game = Game { dice: 7, ..Game::default() };
        let mut seen = [0; DOTS.len()];
        for _ in 0..400 {
            let before = game.lit;
            game.next();
            assert_ne!(game.lit, before);
            seen[game.lit] += 1;
        }
        assert!(seen.iter().all(|times| *times > 5), "{seen:?}");
    }
}
