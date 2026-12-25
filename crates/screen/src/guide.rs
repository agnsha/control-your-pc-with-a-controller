//! The guide at the first start. It teaches one thing at a time, and the
//! person does each of them on their own controller before the next one comes.

use crate::canvas::{Align, Moved};
use crate::facts::{Facts, Switch, Want, WayOut};
use crate::motion::id;
use crate::pad::{self, Spot};
use crate::pages::switch_row;
use crate::theme as t;
use crate::ui::{Kind, Ui};
use crate::window::WINDOW;
use model::{Area, Button, Vec2};

const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Step {
    #[default]
    Connect,
    Steer,
    Click,
    Jump,
    Scroll,
    Speak,
    Pause,
    More,
    Done,
}

const STEPS: [Step; 9] = [
    Step::Connect,
    Step::Steer,
    Step::Click,
    Step::Jump,
    Step::Scroll,
    Step::Speak,
    Step::Pause,
    Step::More,
    Step::Done,
];

/// Seconds between doing something and the next step, to see that it worked.
const ENJOYS: f64 = 1.1;

/// Where the guide is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Guide {
    step: Step,
    /// Things done in this step.
    count: u32,
    /// When the step was done.
    done_s: Option<f64>,
    /// The stick was away from the middle, or the controller was off.
    was: bool,
    scrolled: f32,
    /// There is a box for text.
    boxed: bool,
}

/// The place for text, inside the card around it.
const BOX: Area = Area::new(574.0, 304.0, 966.0, 392.0);

/// What a step says.
struct Words {
    title: &'static str,
    says: String,
    spot: Option<Spot>,
}

impl Guide {
    #[cfg(test)]
    pub(crate) fn at(step: usize) -> Self {
        Self { step: STEPS[step], ..Self::default() }
    }

    /// Where a box for text belongs, in units.
    pub(crate) fn text_box(self) -> Option<Area> {
        (self.step == Step::Speak && self.boxed).then_some(BOX)
    }

    fn place(self) -> usize {
        STEPS.iter().position(|s| *s == self.step).unwrap_or(0)
    }

    fn go(&mut self, by: isize) {
        let next = self.place().saturating_add_signed(by).min(STEPS.len() - 1);
        *self = Self { step: STEPS.get(next).copied().unwrap_or_default(), ..Self::default() };
    }

    fn words(self, facts: &Facts) -> Words {
        let n = facts.names;
        let speak = facts.speak.map_or("the button for speaking", |b| n.of(b));
        let (title, says, spot) = match self.step {
            Step::Connect if facts.pad.name.is_some() => (
                "Hello",
                format!(
                    "Your {} is here. Push one of its sticks to begin.",
                    facts.pad.name.as_deref().unwrap_or("controller")
                ),
                Some(Spot::RightStick),
            ),
            Step::Connect => (
                "Connect your controller",
                "Plug it in with a cable. Or hold PS and Share until its light blinks, then add it in Windows under Bluetooth.".to_owned(),
                Some(Spot::Key(Button::Home)),
            ),
            Step::Steer => (
                "Steer",
                "Push the right stick a little. The pointer goes slowly and exactly. Bring it into the circle.".to_owned(),
                Some(Spot::RightStick),
            ),
            Step::Click => (
                "Click",
                format!("Put the pointer on a dot and pull {}, or press {}.", n.right_trigger(), n.of(Button::Bottom)),
                Some(Spot::RightTrigger),
            ),
            Step::Jump => (
                "Jump",
                "Flick the right stick towards the bright dot and let go at once. The pointer jumps there. Then click it.".to_owned(),
                Some(Spot::RightStick),
            ),
            Step::Scroll => (
                "Scroll",
                "Push the left stick down until you see the end of the list.".to_owned(),
                Some(Spot::LeftStick),
            ),
            Step::Speak => (
                "Speak to type",
                format!("Press {speak} and Windows listens. Say something, then press {speak} again."),
                facts.speak.map(Spot::Key),
            ),
            Step::Pause => (
                "Take a break",
                format!("Hold {} and {} for a second. The controller goes quiet. Do it again and it is back.", n.of(Button::Share), n.of(Button::Options)),
                Some(Spot::Both),
            ),
            Step::More => (
                "Want a little more?",
                "These are off. Switch on what sounds good. You find them all under Extras.".to_owned(),
                None,
            ),
            Step::Done => (
                "That's all",
                "The app learns where you like to go. After ten minutes it is a better shot than now.".to_owned(),
                None,
            ),
        };
        Words { title, says, spot }
    }

    /// Draws the guide. True when it is over.
    pub(crate) fn draw(&mut self, ui: &mut Ui, wants: &mut Vec<Want>, facts: &Facts) -> bool {
        let theme = ui.t;
        let whole = Area::new(-400.0, -400.0, WINDOW.0 + 400.0, WINDOW.1 + 400.0);
        ui.c.fill(whole, 0.0, theme.back);
        let now_s = ui.m.now_s();
        let place = self.place();
        let words = self.words(facts);

        // The controller stays, and the words beside it change.
        pad::draw(ui, at(272.0, 372.0), 1.08, &facts.pad, words.spot.filter(|_| self.done_s.is_none()));
        let page = id("guide", place);
        let there = ui.m.appear(page, true, 0.04);
        let by = if ui.m.calm { 0.0 } else { (1.0 - there) * 16.0 };
        ui.moved(Moved { by: at(by, 0.0), fade: there, ..Moved::default() }, |ui| {
            ui.c.text(words.title, at(556.0, 158.0), t::HUGE, Align::Left, theme.text);
            let face = t::Type { size: 17.0, ..t::BODY };
            ui.c.paragraph(&words.says, at(557.0, 196.0), face, 410.0, Align::Left, theme.soft);
            self.act(ui, wants, facts, Area::new(556.0, 288.0, 984.0, 588.0));
        });
        self.dots(ui, place);

        let skip = Area::new(24.0, WINDOW.1 - 62.0, 128.0, WINDOW.1 - 26.0);
        // Escape does not end it, because a button on the controller is Escape
        // and people try out all of them.
        let over =
            self.step != Step::Done && ui.button(id("guide skip", 0), skip, None, "Skip all", Kind::Quiet);
        let y = WINDOW.1 - 64.0;
        if place > 0 {
            let back = Area::new(784.0, y, 876.0, y + 40.0);
            if ui.button(id("guide back", 0), back, None, "Back", Kind::Quiet) {
                self.go(-1);
                ui.m.keep_going();
                return over;
            }
        }
        let next = Area::new(884.0, y, 1_010.0, y + 40.0);
        let is_plain = matches!(self.step, Step::More | Step::Done) || self.done_s.is_some();
        let (says, kind) = match (self.step == Step::Done, is_plain) {
            (true, _) => ("Start", Kind::Main),
            (false, true) => ("Next", Kind::Main),
            (false, false) => ("Skip this", Kind::Plain),
        };
        let clicked = ui.button(id("guide next", 0), next, None, says, kind);
        let waited = self.done_s.is_some_and(|done| now_s - done > ENJOYS);
        if self.done_s.is_some() {
            ui.m.keep_going();
        }
        if clicked || waited {
            if self.step == Step::Done {
                return true;
            }
            self.go(1);
            ui.m.keep_going();
        }
        over
    }

    /// How far the guide is.
    fn dots(self, ui: &mut Ui, place: usize) {
        let theme = ui.t;
        let left = WINDOW.0 / 2.0 - STEPS.len() as f32 * 9.0;
        for i in 0..STEPS.len() {
            let on = ui.m.glide(id("guide dot", i), f32::from(u8::from(i == place)));
            let past = ui.m.fade(id("guide past", i), i <= place);
            let x = left + i as f32 * 18.0 + if i > place { 10.0 } else { 0.0 };
            let x = ui.m.glide(id("guide dot x", i), x);
            let ink = theme.groove.mix(theme.accent, past);
            ui.c.glide(Area::new(x, 672.0, x + 7.0 + on * 11.0, 679.0), 3.5, ink);
        }
    }

    fn done(&mut self, now_s: f64) {
        self.done_s.get_or_insert(now_s);
    }

    /// The part where the person does it.
    fn act(&mut self, ui: &mut Ui, wants: &mut Vec<Want>, facts: &Facts, area: Area) {
        let now_s = ui.m.now_s();
        match self.step {
            Step::Connect => self.connect(ui, wants, facts, area),
            Step::Steer => self.steer(ui, area),
            Step::Click => {
                self.hit(ui, area, &[(70.0, 80.0), (214.0, 170.0), (350.0, 70.0)], false);
            }
            Step::Jump => {
                self.hit(ui, area, &[(60.0, 60.0), (370.0, 90.0), (110.0, 210.0), (330.0, 220.0)], true);
            }
            Step::Scroll => self.scroll(ui, area),
            Step::Speak => self.speak(ui, wants, facts, area),
            Step::Pause => {
                self.was |= !facts.on && facts.why_off.is_none();
                if self.was && facts.on {
                    self.done(now_s);
                }
                let says = if self.was && !facts.on {
                    "Quiet now. Once more, please."
                } else {
                    "Waiting for both buttons"
                };
                self.tell(ui, area.min + at(0.0, 60.0), says);
            }
            Step::More => more(ui, wants, facts, area),
            Step::Done => {
                let there = ui.m.appear(id("guide tick", 0), true, 0.12);
                let zoom = if ui.m.calm { 1.0 } else { 0.9 + 0.1 * there };
                let middle = area.min + at(44.0, 70.0);
                ui.moved(Moved { zoom, about: middle, fade: there, ..Moved::default() }, |ui| {
                    ui.c.dot(middle, 40.0, ui.t.good.fade(0.16));
                    ui.c.icon_drawn("check", middle, 40.0, 2.4, ui.t.good);
                });
            }
        }
    }

    /// One line that says how it goes, with a tick when it is done.
    fn tell(&self, ui: &mut Ui, place: Vec2, says: &str) {
        let theme = ui.t;
        let done = ui.m.fade(id("guide done", self.place()), self.done_s.is_some());
        let middle = place + at(12.0, -5.0);
        ui.c.ring(middle, 10.0, 1.5, theme.faint.fade(1.0 - done));
        ui.c.dot(middle, 11.0, theme.good.fade(done));
        ui.c.icon_drawn("check", middle, 14.0, 3.0, theme.on_accent.fade(done));
        let (says, ink) = if self.done_s.is_some() { ("Perfect", theme.good) } else { (says, theme.soft) };
        ui.c.text(says, place + at(34.0, 0.0), t::NAME, Align::Left, ink);
    }

    fn connect(&mut self, ui: &mut Ui, wants: &mut Vec<Want>, facts: &Facts, area: Area) {
        if facts.pad.name.is_some() {
            // Not a button: that would click on whatever is below the
            // pointer now.
            if facts.pad.sticks.iter().any(|stick| stick.length() > 0.4) {
                self.done(ui.m.now_s());
            }
            self.tell(ui, area.min + at(0.0, 60.0), "Waiting for a stick");
            return;
        }
        self.tell(ui, area.min + at(0.0, 60.0), "Looking for a controller");
        let place = Area { min: area.min + at(0.0, 96.0), max: area.min + at(236.0, 136.0) };
        if ui.button(id("guide bluetooth", 0), place, Some("bluetooth"), "Bluetooth in Windows", Kind::Plain)
        {
            wants.push(Want::WayOut(WayOut::Bluetooth));
        }
    }

    fn steer(&mut self, ui: &mut Ui, area: Area) {
        let theme = ui.t;
        let field = Area { max: at(area.max.x, area.min.y + 224.0), ..area };
        ui.card(field);
        let goal = field.min + at(320.0, 110.0);
        let inside = ui.mouse().is_some_and(|m| m.distance(goal) < 34.0);
        if inside {
            self.done(ui.m.now_s());
        }
        let on = ui.m.fade(id("guide goal", 0), inside || self.done_s.is_some());
        ui.c.dot(goal, 34.0, theme.accent.fade(0.10).mix(theme.good.fade(0.2), on));
        ui.c.ring(goal, 34.0, 2.0, theme.accent.mix(theme.good, on));
        // A way to the circle.
        for i in 0..7 {
            ui.c.dot(
                field.min + at(70.0 + i as f32 * 30.0, 110.0),
                2.5,
                theme.faint.fade(0.25 + i as f32 * 0.08),
            );
        }
        self.tell(ui, at(area.min.x, field.max.y + 40.0), "Bring the pointer into the circle");
    }

    /// Dots to click, one after the other or in any order.
    fn hit(&mut self, ui: &mut Ui, area: Area, dots: &[(f32, f32)], in_order: bool) {
        let theme = ui.t;
        let field = Area { max: at(area.max.x, area.min.y + 256.0), ..area };
        ui.card(field);
        let wanted = dots.len() as u32;
        let all = (1_u32 << wanted) - 1;
        for (i, (x, y)) in dots.iter().enumerate() {
            let middle = field.min + at(*x, *y);
            let reach = Area { min: middle - at(22.0, 22.0), max: middle + at(22.0, 22.0) };
            let touch = ui.touch(id("guide hit", i + if in_order { 10 } else { 0 }), reach);
            let bit = 1 << i;
            let is_hit = self.count & bit != 0;
            let its_turn = !in_order || self.count.trailing_ones() as usize == i;
            if touch.clicked && its_turn {
                self.count |= bit;
                ui.m.keep_going();
            }
            let hit = ui.m.fade(id("guide was hit", i), is_hit);
            let bright = ui.m.fade(id("guide bright", i), its_turn && !is_hit);
            let ink = theme.groove.mix(theme.accent, bright).mix(theme.good, hit);
            let give = if ui.m.calm { 0.0 } else { touch.down * 1.5 };
            ui.c.dot(middle, 18.0 - give, ink);
            ui.c.icon_drawn("check", middle, 18.0, 3.0, theme.on_accent.fade(hit));
        }
        if self.count == all {
            self.done(ui.m.now_s());
        }
        let left = wanted - self.count.count_ones();
        let says = if left == 1 { "One to go".to_owned() } else { format!("{left} to go") };
        self.tell(ui, at(area.min.x, field.max.y + 36.0), &says);
    }

    fn scroll(&mut self, ui: &mut Ui, area: Area) {
        let theme = ui.t;
        const LINES: usize = 14;
        let field = Area { max: at(area.max.x, area.min.y + 224.0), ..area };
        let longest = LINES as f32 * 44.0 + 12.0 - field.size().y;
        self.scrolled = (self.scrolled - ui.wheel * 44.0).clamp(0.0, longest);
        if self.scrolled >= longest - 1.0 {
            self.done(ui.m.now_s());
        }
        let by = ui.m.glide(id("guide scroll", 0), self.scrolled);
        ui.card(field);
        ui.clipped(field, |ui| {
            for i in 0..LINES {
                let top = field.min.y + 12.0 + i as f32 * 44.0 - by;
                let last = i + 1 == LINES;
                let line = Area::new(field.min.x + 12.0, top, field.max.x - 24.0, top + 36.0);
                ui.c.glide(line, 9.0, if last { theme.tint } else { theme.raised.fade(0.8) });
                let says = if last { "The end".to_owned() } else { format!("Line {}", i + 1) };
                let ink = if last { theme.accent } else { theme.soft };
                ui.c.text(&says, at(line.min.x + 14.0, top + 23.0), t::LABEL, Align::Left, ink);
            }
            let long = field.size().y - 16.0;
            let part = long * field.size().y / (longest + field.size().y);
            let top = field.min.y + 8.0 + (long - part) * by / longest;
            ui.c.glide(Area::new(field.max.x - 10.0, top, field.max.x - 5.0, top + part), 2.5, theme.faint);
        });
        self.tell(ui, at(area.min.x, field.max.y + 40.0), "Scroll to the end");
    }

    fn speak(&mut self, ui: &mut Ui, wants: &mut Vec<Want>, facts: &Facts, area: Area) {
        let now_s = ui.m.now_s();
        self.boxed = facts.speech_needs.is_none();
        self.was |= facts.speaking;
        if self.was && facts.heard && !facts.speaking {
            self.done(now_s);
        }
        if let Some(way) = facts.speech_needs {
            let theme = ui.t;
            ui.c.paragraph(&facts.speech, area.min + at(0.0, 52.0), t::BODY, 410.0, Align::Left, theme.amber);
            let place = Area { min: area.min + at(0.0, 96.0), max: area.min + at(212.0, 136.0) };
            if ui.button(id("guide speech", 0), place, Some("mic"), "Open its settings", Kind::Plain) {
                wants.push(Want::WayOut(way));
            }
            return;
        }
        // The box itself is a real one, so that Windows can type into it.
        ui.card(Area { min: BOX.min - at(18.0, 16.0), max: BOX.max + at(18.0, 16.0) });
        let says = match (facts.speaking, facts.heard) {
            (true, _) => "Listening. Press it again to stop.",
            (false, true) => "Press it once more",
            (false, false) => "Waiting for the button",
        };
        self.tell(ui, at(area.min.x, BOX.max.y + 58.0), says);
    }
}

/// A few extras to begin with.
fn more(ui: &mut Ui, wants: &mut Vec<Want>, facts: &Facts, area: Area) {
    let rows = [
        (Switch::GlideScroll, "wind", "Gliding pages", "Pages glide on, as on a phone"),
        (Switch::Hop, "move-diagonal-2", "Hop with the arrows", "The arrows go from button to button"),
        (Switch::FindPointer, "radar", "Find the pointer", "Shake the stick to see where it is"),
        (Switch::Wheel, "circle-dot", "Quick wheel", "Eight quick actions while L1 is held"),
    ];
    for (i, (switch, icon, name, says)) in rows.into_iter().enumerate() {
        let top = area.min.y + i as f32 * 70.0;
        let row = Area::new(area.min.x, top, area.max.x, top + 62.0);
        let on = facts.switches.contains(&switch);
        ui.card(row);
        if switch_row(ui, id("guide more", i), row, icon, name, says, on) {
            wants.push(Want::Switch(switch, !on));
        }
    }
}
