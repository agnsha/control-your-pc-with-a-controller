//! Lays out each page.

use crate::canvas::{Align, Canvas, Weight};
use crate::scene::{Menu, Message, Scene, Score, Table, TypingPage};
use crate::theme as t;
use crate::{PAGE, draw_keyboard};
use brain::Shift;
use model::{Button, Vec2};

const EDGE: f32 = 70.0;
const MENU_ROW: f32 = 38.0;
const MENU_HEADING: f32 = 38.0;
const MENU_TOP: f32 = 138.0;
const WIDE: f32 = PAGE.0 - 2.0 * EDGE;

/// Draws scenes and remembers where the clickable lines are.
#[derive(Debug)]
pub struct Painter {
    canvas: Canvas,
    /// Top and bottom of each menu line, in page units.
    rows: Vec<(f32, f32)>,
}

impl Painter {
    /// Prepares the fonts.
    ///
    /// # Errors
    /// If a font inside the app is damaged.
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self { canvas: Canvas::new()?, rows: Vec::new() })
    }

    /// Draws a scene at this size in pixels. The picture stays available
    /// from [`Painter::canvas`].
    pub fn draw(&mut self, scene: &Scene, width: u32, height: u32) {
        self.rows.clear();
        if !self.canvas.begin(width, height, PAGE, t::BACKGROUND) {
            return;
        }
        match scene {
            Scene::Message(message) => self.message(message),
            Scene::Menu(menu) => self.menu(menu),
            Scene::Typing(page) => self.typing(page),
            Scene::Score(score) => self.score(score),
            Scene::Table(table) => self.table(table),
        }
    }

    /// The picture drawn last.
    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// The menu line at this pixel, if there is one.
    #[must_use]
    pub fn row_at(&self, x: f32, y: f32) -> Option<usize> {
        let at = self.canvas.to_page(x, y);
        let inside = at.x >= EDGE && at.x <= PAGE.0 - EDGE;
        self.rows.iter().position(|(top, bottom)| inside && at.y >= *top && at.y < *bottom)
    }

    fn line(&mut self, text: &str, x: f32, y: f32, size: f32, weight: Weight, ink: t::Ink) -> f32 {
        self.canvas.text(text, Vec2::new(x, y), size, weight, Align::Left, ink)
    }

    fn heading(&mut self, title: &str) {
        self.line(title, EDGE, 78.0, t::SIZE_TITLE, Weight::Bold, t::TEXT);
    }

    fn hint(&mut self, hint: &str) {
        self.line(hint, EDGE, PAGE.1 - 34.0, t::SIZE_SMALL, Weight::Regular, t::TEXT_SOFT);
    }

    fn bar(&mut self, at: Vec2, width: f32, done: f32) {
        self.canvas.rounded(at, Vec2::new(width, 6.0), 3.0, t::KEY);
        let done = width * done.clamp(0.0, 1.0);
        if done >= 6.0 {
            self.canvas.rounded(at, Vec2::new(done, 6.0), 3.0, t::ACCENT);
        }
    }

    fn message(&mut self, message: &Message) {
        self.heading(&message.title);
        let mut y = 134.0;
        for paragraph in &message.lines {
            for line in self.canvas.wrap(paragraph, WIDE.min(820.0), t::SIZE_BODY + 2.0, Weight::Regular) {
                self.line(&line, EDGE, y, t::SIZE_BODY + 2.0, Weight::Regular, t::TEXT);
                y += 30.0;
            }
            y += 12.0;
        }
        if let Some(done) = message.progress {
            self.bar(Vec2::new(EDGE, y + 6.0), 420.0, done);
        }
        self.hint(&message.hint);
    }

    fn menu(&mut self, menu: &Menu) {
        self.heading(&menu.title);
        self.line(&menu.subtitle, EDGE, 108.0, t::SIZE_BODY, Weight::Regular, t::TEXT_SOFT);
        let mut y = MENU_TOP;
        for (i, row) in menu.rows.iter().enumerate() {
            if let Some(heading) = &row.heading {
                y += MENU_HEADING;
                self.line(heading, EDGE, y - 10.0, t::SIZE_SMALL, Weight::Regular, t::TEXT_FAINT);
            }
            let focused = i == menu.focus;
            if focused {
                let at = Vec2::new(EDGE - 16.0, y);
                self.canvas.rounded(at, Vec2::new(WIDE + 32.0, MENU_ROW), 9.0, t::PANEL);
                self.canvas.rounded(
                    at + Vec2::new(0.0, 9.0),
                    Vec2::new(4.0, MENU_ROW - 18.0),
                    2.0,
                    t::ACCENT,
                );
            }
            self.rows.push((y, y + MENU_ROW));
            let ink = if row.enabled { t::TEXT } else { t::TEXT_FAINT };
            let baseline = y + MENU_ROW / 2.0 + t::SIZE_BODY * 0.36;
            let weight = if focused { Weight::Bold } else { Weight::Regular };
            self.line(&row.label, EDGE, baseline, t::SIZE_BODY, weight, ink);
            self.line(
                &row.detail,
                EDGE + 260.0,
                baseline,
                t::SIZE_SMALL + 1.0,
                Weight::Regular,
                t::TEXT_SOFT,
            );
            if let Some(value) = &row.value {
                let shown = if focused { format!("\u{2039}  {value}  \u{203a}") } else { value.clone() };
                let at = Vec2::new(PAGE.0 - EDGE, baseline);
                self.canvas.text(&shown, at, t::SIZE_BODY, Weight::Regular, Align::Right, ink);
            }
            y += MENU_ROW;
        }
        if let Some(notice) = &menu.notice {
            self.line(notice, EDGE, PAGE.1 - 62.0, t::SIZE_SMALL + 1.0, Weight::Regular, t::WRONG);
        }
        self.hint(&menu.hint);
    }

    fn typing(&mut self, page: &TypingPage) {
        self.line(&page.way, EDGE, 46.0, t::SIZE_BODY, Weight::Bold, t::TEXT);
        let right = Vec2::new(PAGE.0 - EDGE, 46.0);
        self.canvas.text(&page.stage, right, t::SIZE_BODY, Weight::Regular, Align::Right, t::TEXT_SOFT);
        self.bar(Vec2::new(EDGE, 60.0), WIDE, page.progress);

        self.line(&page.wanted, EDGE, 126.0, t::SIZE_PHRASE, Weight::Regular, t::TEXT_SOFT);
        self.typed_line(page, 176.0);

        let height =
            draw_keyboard(&mut self.canvas, &page.view, page.names, page.picks, Vec2::new(EDGE, 226.0), WIDE);
        let y = 226.0 + height + 34.0;
        self.button_row(page, y);
    }

    /// What is typed, with words that differ from the phrase in red. Words
    /// are compared by their place, so one slip doesn't redden the rest.
    fn typed_line(&mut self, page: &TypingPage, y: f32) {
        let mut x = EDGE;
        let mut wanted = page.wanted.split(' ');
        let words: Vec<&str> = page.typed.split_inclusive(' ').collect();
        for (i, word) in words.iter().enumerate() {
            let right = wanted.next().is_some_and(|w| fits(word, w, i + 1 == words.len()));
            let ink = if right { t::TEXT } else { t::WRONG };
            x += self.line(word, x, y, t::SIZE_PHRASE, Weight::Regular, ink);
        }
        self.canvas.rounded(Vec2::new(x + 2.0, y - 26.0), Vec2::new(3.0, 34.0), 1.5, t::ACCENT);
        if page.view.missed {
            let text = "No word fits that swipe. Try again, or press the letters one by one.";
            self.line(text, x + 20.0, y, t::SIZE_SMALL + 1.0, Weight::Regular, t::WRONG);
        } else if page.typed.trim_end().eq_ignore_ascii_case(&page.wanted) {
            let next = format!("{} for the next one", page.names.of(Button::Options));
            self.line(&next, x + 20.0, y, t::SIZE_SMALL + 1.0, Weight::Regular, t::GOOD);
        }
    }

    fn button_row(&mut self, page: &TypingPage, y: f32) {
        let n = page.names;
        let shift = match page.view.shift {
            Shift::Off => "Capital",
            Shift::Once => "Capital: next letter",
            Shift::Caps => "Capitals on",
        };
        let mut x = EDGE;
        for (button, does) in [
            (n.of(Button::Top), "Space"),
            (n.of(Button::Left), "Backspace"),
            (n.of(Button::Down), if page.picks { "Undo word" } else { "" }),
            (n.of(Button::R1), shift),
            (n.of(Button::L1), "123"),
            (n.of(Button::Options), "Next"),
            (n.of(Button::Right), "Pause"),
        ] {
            if does.is_empty() {
                continue;
            }
            x += self.line(button, x, y, t::SIZE_SMALL, Weight::Bold, t::TEXT) + 7.0;
            x += self.line(does, x, y, t::SIZE_SMALL, Weight::Regular, t::TEXT_SOFT) + 26.0;
        }
    }

    fn score(&mut self, score: &Score) {
        self.heading(&score.title);
        let speed = format!("{:.1}", score.speed);
        let width = self.line(&speed, EDGE, 196.0, t::SIZE_BIG, Weight::Bold, t::TEXT);
        self.line(
            "words a minute",
            EDGE + width + 16.0,
            196.0,
            t::SIZE_BODY + 4.0,
            Weight::Regular,
            t::TEXT_SOFT,
        );
        let mut y = 252.0;
        for line in &score.lines {
            self.line(&line.label, EDGE, y, t::SIZE_BODY, Weight::Regular, t::TEXT_SOFT);
            self.line(&line.value, EDGE + 330.0, y, t::SIZE_BODY, Weight::Bold, t::TEXT);
            y += 32.0;
        }
        if let Some(focus) = score.rate {
            y += 34.0;
            self.line("How tired does your wrist feel?", EDGE, y, t::SIZE_BODY + 2.0, Weight::Bold, t::TEXT);
            y += 24.0;
            for n in 1..=5_u8 {
                let at = Vec2::new(EDGE + f32::from(n - 1) * 70.0, y);
                let (fill, ink) = if n == focus { (t::ACCENT, t::ON_ACCENT) } else { (t::KEY, t::TEXT) };
                self.canvas.rounded(at, Vec2::new(58.0, 48.0), 9.0, fill);
                let middle = at + Vec2::new(29.0, 31.0);
                self.canvas.text(
                    &n.to_string(),
                    middle,
                    t::SIZE_BODY + 2.0,
                    Weight::Bold,
                    Align::Center,
                    ink,
                );
            }
            self.line("Fresh", EDGE, y + 74.0, t::SIZE_SMALL, Weight::Regular, t::TEXT_FAINT);
            let end = Vec2::new(EDGE + 4.0 * 70.0 + 58.0, y + 74.0);
            self.canvas.text("Worn out", end, t::SIZE_SMALL, Weight::Regular, Align::Right, t::TEXT_FAINT);
        }
        self.hint(&score.hint);
    }

    fn table(&mut self, table: &Table) {
        const NAMES: f32 = 200.0;
        const BARS: f32 = 440.0;
        self.heading(&table.title);
        let mut y = 116.0;
        for line in self.canvas.wrap(&table.verdict, WIDE, t::SIZE_BODY + 1.0, Weight::Regular) {
            self.line(&line, EDGE, y, t::SIZE_BODY + 1.0, Weight::Regular, t::TEXT);
            y += 27.0;
        }
        y += 30.0;
        let top = y;
        let fastest = table.rows.iter().map(|r| r.speed).fold(table.mark, f32::max).max(1.0);
        let start = EDGE + NAMES;
        for row in &table.rows {
            self.line(&row.name, EDGE, y + 25.0, t::SIZE_BODY, Weight::Regular, t::TEXT);
            let long = (BARS * row.speed / fastest).max(4.0);
            let ink = if row.speed >= table.mark { t::ACCENT } else { t::ACCENT.fade(130) };
            self.canvas.rounded(Vec2::new(start, y + 6.0), Vec2::new(long, 26.0), 4.0, ink);
            let speed = format!("{:.1}", row.speed);
            self.line(&speed, start + BARS + 24.0, y + 25.0, t::SIZE_BODY, Weight::Bold, t::TEXT);
            self.line(
                &row.detail,
                start + BARS + 90.0,
                y + 25.0,
                t::SIZE_SMALL,
                Weight::Regular,
                t::TEXT_SOFT,
            );
            y += 50.0;
        }
        if !table.rows.is_empty() {
            let x = start + BARS * table.mark / fastest;
            self.canvas.trail([Vec2::new(x, top - 8.0), Vec2::new(x, y)].into_iter(), 1.5, t::TEXT_SOFT);
            let note = format!("goal: {:.0} words a minute", table.mark);
            self.canvas.text(
                &note,
                Vec2::new(x, y + 20.0),
                t::SIZE_SMALL,
                Weight::Regular,
                Align::Center,
                t::TEXT_SOFT,
            );
        }
        self.hint(&table.hint);
    }
}

/// Is this typed word right so far? The last one may still be unfinished.
fn fits(typed: &str, wanted: &str, unfinished: bool) -> bool {
    let (typed, wanted) = (typed.to_lowercase(), wanted.to_lowercase());
    match typed.strip_suffix(' ') {
        Some(finished) => finished == wanted,
        None => typed == wanted || unfinished && wanted.starts_with(&typed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unfinished_word_is_right_as_long_as_it_can_still_become_the_word() {
        assert!(fits("lea", "leave", true));
        assert!(fits("Leave ", "leave", false));
        assert!(!fits("lea ", "leave", true), "a space finishes it");
        assert!(!fits("leaf", "leave", true));
        assert!(!fits("leaves", "leave", true));
        assert!(!fits("lea", "leave", false));
    }
}
