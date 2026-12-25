//! The app's own window: the controller with what its buttons do, and the
//! settings.
//!
//! Drawing it also gives the list of things in it that can be clicked, so
//! that what is seen and what can be used are always the same.

use crate::ButtonNames;
use crate::canvas::{Align, Canvas, Weight};
use crate::theme::{self as t, Ink};
use brain::Does;
use model::{Area, Button, ButtonSet, Vec2};

/// Width and height that it is laid out for.
pub const PANEL: (f32, f32) = (980.0, 660.0);

const RAIL: f32 = 184.0;
const HEAD: f32 = 76.0;
const EDGE: f32 = 28.0;
const ROW: f32 = 50.0;

/// The pages, in the order of the list at the side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The picture of the controller.
    #[default]
    Buttons,
    /// How the pointer moves.
    Pointer,
    /// What can be switched off.
    Extras,
    /// Everything else.
    General,
}

/// Settings that are on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // The words beside each switch explain it.
pub enum Switch {
    LockOn,
    Frame,
    Swipes,
    Wheel,
    Gestures,
    Light,
    Rumble,
    Games,
    Video,
    AutoStart,
}

/// Settings with a slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // The words beside each slider explain it.
pub enum Slide {
    Stickiness,
    Reach,
    Swipe,
    Pointer,
    Scroll,
}

/// Something in the window that can be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Goes to a page.
    Page(Page),
    /// Switches the controller on or off.
    OnOff,
    /// Changes a setting.
    Switch(Switch),
    /// Drags a slider.
    Slide(Slide),
    /// Shows what a button can do.
    Button(Button),
    /// Gives the chosen button this to do.
    Does(Does),
    /// Shows the buttons for one of the programs, or for all of them.
    Program(Option<usize>),
    /// Closes the list without a change.
    Cancel,
    /// A tile for trying the pointer.
    Tile(usize),
    /// Forgets what was learned.
    Forget,
    /// Measures the resting controller.
    HoldStill,
    /// Opens Windows' own settings for speech.
    Speech,
    /// Opens the settings file.
    File,
}

/// Where a control is, in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Its place.
    pub area: Area,
    /// What it is.
    pub control: Control,
}

/// The controller in the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// Its name, or `None` when there is no controller.
    pub name: Option<String>,
    /// How it is connected, and its battery.
    pub detail: String,
    /// The battery is nearly empty.
    pub low: bool,
    /// Buttons that are down.
    pub buttons: ButtonSet,
    /// The left and right stick.
    pub sticks: [Vec2; 2],
    /// The left and right trigger, 0 to 1.
    pub triggers: [f32; 2],
    /// Fingers on the touchpad.
    pub touches: [Option<Vec2>; 2],
}

/// Everything the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// The page on show.
    pub page: Page,
    /// What the buttons are called.
    pub names: ButtonNames,
    /// The controller.
    pub pad: Shown,
    /// The controller moves the pointer now.
    pub on: bool,
    /// Why it does not, when the person did not switch it off.
    pub why_off: Option<&'static str>,
    /// What the buttons do, for the program chosen below.
    pub layout: Vec<(Button, Does)>,
    /// Programs to choose from.
    pub programs: Vec<String>,
    /// The chosen one.
    pub program: Option<usize>,
    /// The button whose list of actions is open.
    pub choosing: Option<Button>,
    /// Switches that are on.
    pub switches: Vec<Switch>,
    /// Places of the sliders, 0 to 1, and what they say.
    pub slides: Vec<(Slide, f32, String)>,
    /// What there is to say about learning.
    pub learned: String,
    /// Something was learned.
    pub can_forget: bool,
    /// Whether speaking works on this PC.
    pub speech: String,
    /// Speaking needs something from the person.
    pub speech_needs: bool,
    /// The tile that was clicked last.
    pub tile: Option<usize>,
    /// What the mouse is over.
    pub over: Option<Control>,
    /// What the keyboard is on.
    pub focus: Option<Control>,
    /// At the foot of the last page.
    pub version: String,
}

/// Draws the window.
#[derive(Debug)]
pub struct PanelPainter {
    canvas: Canvas,
    hits: Vec<(Area, Control)>,
}

const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

impl PanelPainter {
    /// Prepares the fonts.
    ///
    /// # Errors
    /// If a font inside the app is damaged.
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self { canvas: Canvas::new()?, hits: Vec::new() })
    }

    /// The picture that was drawn last.
    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// Draws everything, and tells where the controls are.
    pub fn draw(&mut self, width: u32, height: u32, panel: &Panel) -> Vec<Hit> {
        self.hits.clear();
        if !self.canvas.begin(width, height, PANEL, t::BACKGROUND) {
            return Vec::new();
        }
        self.head(panel);
        self.rail(panel);
        match (panel.page, panel.choosing) {
            (Page::Buttons, Some(button)) => self.choices(panel, button),
            (Page::Buttons, None) => self.buttons(panel),
            (Page::Pointer, _) => self.pointer(panel),
            (Page::Extras, _) => self.extras(panel),
            (Page::General, _) => self.general(panel),
        }
        if let Some(focus) = panel.focus
            && let Some((area, _)) = self.hits.iter().find(|(_, c)| *c == focus).copied()
        {
            let grow = at(3.0, 3.0);
            self.canvas.outline(area.min - grow, area.size() + grow * 2.0, 12.0, 2.0, t::TEXT);
        }
        let place = |p: Vec2| self.canvas.to_pixels(p);
        let hits = self.hits.iter();
        hits.map(|(a, control)| Hit {
            area: Area { min: place(a.min), max: place(a.max) },
            control: *control,
        })
        .collect()
    }

    fn hit(&mut self, min: Vec2, size: Vec2, control: Control) {
        self.hits.push((Area { min, max: min + size }, control));
    }

    fn say(&mut self, text: &str, at: Vec2, size: f32, weight: Weight, align: Align, ink: Ink) {
        self.canvas.text(text, at, size, weight, align, ink);
    }

    /// The controller's name and battery, and the main switch.
    fn head(&mut self, panel: &Panel) {
        let name = panel.pad.name.as_deref().unwrap_or("No controller yet");
        self.say(name, at(EDGE, 36.0), 21.0, Weight::Bold, Align::Left, t::TEXT);
        let detail = if panel.pad.name.is_some() {
            panel.pad.detail.as_str()
        } else {
            "Connect one with a cable or Bluetooth. Close Steam if it doesn't show up."
        };
        let ink = if panel.pad.low { t::AMBER } else { t::TEXT_SOFT };
        self.say(detail, at(EDGE, 59.0), t::SIZE_SMALL, Weight::Regular, Align::Left, ink);
        let right = PANEL.0 - EDGE;
        let says = match (panel.on, panel.why_off) {
            (true, _) => "Controls the PC",
            (false, Some(why)) => why,
            (false, None) => "Switched off",
        };
        self.say(says, at(right - 60.0, 47.0), t::SIZE_SMALL, Weight::Regular, Align::Right, t::TEXT_SOFT);
        self.switch(at(right - 46.0, 29.0), panel.on, Control::OnOff, panel);
        self.canvas.rounded(at(0.0, HEAD), at(PANEL.0, 1.0), 0.0, t::KEY_QUIET);
    }

    fn rail(&mut self, panel: &Panel) {
        let pages = [
            (Page::Buttons, "Controller"),
            (Page::Pointer, "Pointer"),
            (Page::Extras, "Extras"),
            (Page::General, "General"),
        ];
        for (i, (page, name)) in pages.into_iter().enumerate() {
            let (min, size) = (at(16.0, HEAD + 18.0 + i as f32 * 46.0), at(RAIL - 32.0, 40.0));
            let control = Control::Page(page);
            let chosen = page == panel.page;
            if chosen || panel.over == Some(control) {
                self.canvas.rounded(min, size, 8.0, if chosen { t::KEY } else { t::PANEL });
            }
            if chosen {
                self.canvas.rounded(min + at(0.0, 11.0), at(3.0, 18.0), 1.5, t::ACCENT);
            }
            let ink = if chosen { t::TEXT } else { t::TEXT_SOFT };
            let weight = if chosen { Weight::Bold } else { Weight::Regular };
            self.say(name, min + at(16.0, 26.0), 16.0, weight, Align::Left, ink);
            self.hit(min, size, control);
        }
    }

    fn title(&mut self, title: &str, under: &str) {
        let x = RAIL + 12.0;
        self.say(title, at(x, HEAD + 44.0), 24.0, Weight::Bold, Align::Left, t::TEXT);
        self.say(under, at(x, HEAD + 68.0), t::SIZE_SMALL, Weight::Regular, Align::Left, t::TEXT_SOFT);
    }

    // The page with the controller.

    fn buttons(&mut self, panel: &Panel) {
        self.title("What the buttons do", "Press one to see it light up. Click a line to change it.");
        self.programs(panel);
        let (top, width) = (HEAD + 150.0, 208.0);
        let (left, right) = (RAIL + 12.0, PANEL.0 - EDGE - width);
        let fixed = |name: String, does: &'static str, lit| (name, does, lit, None);
        let names = panel.names;
        let (down, sticks, triggers) = (panel.pad.buttons, panel.pad.sticks, panel.pad.triggers);
        let of = |button: Button| {
            let does = panel.layout.iter().find(|(b, _)| *b == button).map_or(Does::Nothing, |(_, d)| *d);
            // Not every make has a name of its own for pressing a stick.
            let name = match names.of(button) {
                name @ ("Left stick" | "Right stick") => format!("{name}, pressed"),
                name => name.to_owned(),
            };
            (name, does.name(), down.has(button), Some(button))
        };
        let pushed = |stick: Vec2| stick.length() > 0.15;
        let arrows = [Button::Up, Button::Down, Button::DpadLeft, Button::DpadRight];
        let on_the_left = [
            fixed(names.left_trigger().into(), "Aim by tilting, held", triggers[0] > 0.1),
            fixed(names.of(Button::L1).into(), "Quick wheel, held", down.has(Button::L1)),
            of(Button::Share),
            fixed("Arrows".into(), "Arrow keys", arrows.into_iter().any(|b| down.has(b))),
            fixed("Left stick".into(), "Scroll", pushed(sticks[0])),
            of(Button::LeftStick),
            fixed("Touchpad".into(), "Pointer, scroll, zoom", pad_used(&panel.pad)),
        ];
        let on_the_right = [
            fixed(names.right_trigger().into(), "Click", triggers[1] > 0.1),
            of(Button::R1),
            of(Button::Options),
            of(Button::Top),
            of(Button::Right),
            of(Button::Bottom),
            of(Button::Left),
            fixed("Right stick".into(), "Pointer", pushed(sticks[1])),
            of(Button::RightStick),
        ];
        for (x, rows) in [(left, &on_the_left[..]), (right, &on_the_right[..])] {
            for (i, (name, does, lit, button)) in rows.iter().enumerate() {
                self.button_row(at(x, top + i as f32 * 42.0), width, (name, does, *lit), *button, panel);
            }
        }
        let middle = (left + width + right) / 2.0;
        self.pad(at(middle, top + 130.0), &panel.pad);
        let hint =
            format!("Hold {} and {} to switch off", names.of(Button::Share), names.of(Button::Options));
        self.say(
            &hint,
            at(middle, top + 300.0),
            t::SIZE_SMALL,
            Weight::Regular,
            Align::Center,
            t::TEXT_FAINT,
        );
    }

    fn button_row(
        &mut self,
        min: Vec2,
        width: f32,
        (name, does, lit): (&str, &str, bool),
        button: Option<Button>,
        panel: &Panel,
    ) {
        let size = at(width, 38.0);
        let over = button.is_some_and(|b| panel.over == Some(Control::Button(b)));
        if lit {
            self.canvas.rounded(min, size, 8.0, t::ACCENT);
        } else if button.is_some() {
            self.canvas.rounded(min, size, 8.0, if over { t::KEY } else { t::PANEL });
        }
        let (first, second) = if lit { (t::ON_ACCENT, t::ON_ACCENT) } else { (t::TEXT_SOFT, t::TEXT) };
        self.say(name, min + at(11.0, 16.0), 12.0, Weight::Regular, Align::Left, first);
        self.say(does, min + at(11.0, 31.0), t::SIZE_SMALL, Weight::Regular, Align::Left, second);
        if let Some(button) = button {
            self.hit(min, size, Control::Button(button));
        }
    }

    /// For which programs the buttons on this page count.
    fn programs(&mut self, panel: &Panel) {
        let mut x = RAIL + 12.0;
        let y = HEAD + 88.0;
        let all = [(None, "Everywhere")];
        let some = panel.programs.iter().enumerate().map(|(i, name)| (Some(i), name.as_str()));
        for (which, name) in all.into_iter().chain(some) {
            let name = if which.is_some() { format!("Only {name}") } else { name.to_owned() };
            let width = self.canvas.text_width(&name, t::SIZE_SMALL, Weight::Regular) + 26.0;
            if x + width > PANEL.0 - EDGE {
                break;
            }
            let (min, size, control) = (at(x, y), at(width, 32.0), Control::Program(which));
            let chosen = panel.program == which;
            let ink = match (chosen, panel.over == Some(control)) {
                (true, _) => t::KEY,
                (false, true) => t::PANEL,
                (false, false) => t::BACKGROUND,
            };
            self.canvas.rounded(min, size, 16.0, ink);
            self.canvas.outline(min, size, 16.0, 1.0, if chosen { t::ACCENT } else { t::KEY });
            let ink = if chosen { t::TEXT } else { t::TEXT_SOFT };
            self.say(&name, min + at(13.0, 21.0), t::SIZE_SMALL, Weight::Regular, Align::Left, ink);
            self.hit(min, size, control);
            x += width + 8.0;
        }
    }

    /// A controller of no particular make, about 320 wide.
    fn pad(&mut self, middle: Vec2, pad: &Shown) {
        let there = pad.name.is_some();
        let body = if there { t::KEY } else { t::KEY_QUIET };
        let p = |x: f32, y: f32| middle + at(x, y);
        let lit = |yes: bool| if yes { t::ACCENT } else { t::TEXT_FAINT };
        // Shoulders and triggers behind the body.
        for (side, trigger, shoulder) in
            [(-1.0, pad.triggers[0], Button::L1), (1.0, pad.triggers[1], Button::R1)]
        {
            let left = side * 98.0 - 30.0;
            self.canvas.rounded(p(left + 4.0, -108.0), at(52.0, 30.0), 10.0, t::KEY_QUIET);
            if trigger > 0.02 {
                let high = 30.0 * trigger.clamp(0.0, 1.0);
                self.canvas.rounded(p(left + 4.0, -108.0 + 30.0 - high), at(52.0, high), 8.0, t::ACCENT);
            }
            let ink = if pad.buttons.has(shoulder) { t::ACCENT } else { t::TEXT_FAINT.fade(150) };
            self.canvas.rounded(p(left, -84.0), at(60.0, 16.0), 7.0, ink);
        }
        self.canvas.body(middle, body);

        let touchpad = pad.buttons.has(Button::Touchpad);
        self.canvas.rounded(
            p(-46.0, -62.0),
            at(92.0, 46.0),
            7.0,
            if touchpad { t::ACCENT } else { t::PANEL },
        );
        for finger in pad.touches.into_iter().flatten() {
            self.canvas.ring(p(-42.0 + finger.x * 84.0, -58.0 + finger.y * 38.0), 4.0, 3.0, t::ACCENT);
        }
        for (x, button) in [(-60.0, Button::Share), (54.0, Button::Options)] {
            self.canvas.rounded(p(x, -60.0), at(6.0, 15.0), 3.0, lit(pad.buttons.has(button)));
        }

        let cross = p(-98.0, -18.0);
        for (x, y, button) in [
            (0.0, -16.0, Button::Up),
            (0.0, 16.0, Button::Down),
            (-16.0, 0.0, Button::DpadLeft),
            (16.0, 0.0, Button::DpadRight),
        ] {
            self.canvas.rounded(
                cross + at(x - 7.5, y - 7.5),
                at(15.0, 15.0),
                4.0,
                lit(pad.buttons.has(button)),
            );
        }
        let four = p(98.0, -18.0);
        for (x, y, button) in [
            (0.0, -20.0, Button::Top),
            (0.0, 20.0, Button::Bottom),
            (-20.0, 0.0, Button::Left),
            (20.0, 0.0, Button::Right),
        ] {
            self.canvas.dot(four + at(x, y), 9.5, lit(pad.buttons.has(button)));
        }
        for (x, stick, button) in
            [(-47.0, pad.sticks[0], Button::LeftStick), (47.0, pad.sticks[1], Button::RightStick)]
        {
            let hole = p(x, 28.0);
            self.canvas.dot(hole, 25.0, t::BACKGROUND);
            let pushed = stick.length() > 0.15;
            let top = hole + stick * 9.0;
            let ink = if pad.buttons.has(button) || pushed { t::ACCENT } else { t::TEXT_FAINT };
            self.canvas.dot(top, 16.0, ink);
            self.canvas.ring(top, 10.0, 1.5, t::BACKGROUND.fade(90));
        }
    }

    /// The list of everything a button can do.
    fn choices(&mut self, panel: &Panel, button: Button) {
        let name = panel.names.of(button);
        let whose = panel.program.and_then(|i| panel.programs.get(i));
        let under = whose.map_or("In every program that has nothing of its own.".to_owned(), |program| {
            format!("Only while {program} is in front.")
        });
        self.title(&format!("What should {name} do?"), &under);
        let now = panel.layout.iter().find(|(b, _)| *b == button).map(|(_, d)| *d);
        let (columns, gap) = (4, 8.0);
        let width = (PANEL.0 - EDGE - RAIL - 12.0 - gap * 3.0) / columns as f32;
        for (i, does) in Does::ALL.into_iter().enumerate() {
            let place = at((i % columns) as f32 * (width + gap), (i / columns) as f32 * 48.0);
            let (min, size) = (at(RAIL + 12.0, HEAD + 92.0) + place, at(width, 40.0));
            let control = Control::Does(does);
            let chosen = now == Some(does);
            let ink = match (chosen, panel.over == Some(control)) {
                (true, _) => t::ACCENT,
                (false, true) => t::KEY,
                (false, false) => t::PANEL,
            };
            self.canvas.rounded(min, size, 8.0, ink);
            let ink = if chosen { t::ON_ACCENT } else { t::TEXT };
            self.say(does.name(), min + at(12.0, 25.0), t::SIZE_SMALL, Weight::Regular, Align::Left, ink);
            self.hit(min, size, control);
        }
        self.push_button(at(RAIL + 12.0, PANEL.1 - 64.0), "Keep it as it is", Control::Cancel, panel);
    }

    // The page about the pointer.

    fn pointer(&mut self, panel: &Panel) {
        self.title("Pointer", "Everything counts at once, so you can try it while you change it.");
        let mut y = HEAD + 86.0;
        y = self.group(y, 2);
        let rows = [
            (Switch::LockOn, "Lock on to buttons", "A push of the right stick jumps to what you mean"),
            (Switch::Frame, "Show where it goes", "A thin frame around the button"),
        ];
        for (i, (switch, name, about)) in rows.into_iter().enumerate() {
            self.switch_row(y + i as f32 * ROW, (name, about), switch, panel);
        }
        y = self.group(y + 2.0 * ROW + 12.0, 5);
        let rows = [
            (Slide::Stickiness, "Stickiness", "How hard you push to leave a button"),
            (Slide::Reach, "Jump distance", "How far the same push goes"),
            (Slide::Swipe, "Very fast flick", "How fast up or down has to be for windows and taskbar"),
            (Slide::Pointer, "Pointer speed", "When you keep holding the stick"),
            (Slide::Scroll, "Scroll speed", "With the left stick"),
        ];
        for (i, (slide, name, about)) in rows.into_iter().enumerate() {
            self.slide_row(y + i as f32 * ROW, (name, about), slide, panel);
        }
        y += 5.0 * ROW + 14.0;
        self.say(
            "Try it here",
            at(RAIL + 12.0, y + 25.0),
            t::SIZE_SMALL,
            Weight::Regular,
            Align::Left,
            t::TEXT_SOFT,
        );
        for i in 0..11 {
            let (min, size) = (at(RAIL + 104.0 + i as f32 * 40.0, y + 4.0), at(32.0, 32.0));
            let ink = match (panel.tile == Some(i), panel.over == Some(Control::Tile(i))) {
                (true, _) => t::GOOD,
                (false, true) => t::KEY,
                (false, false) => t::PANEL,
            };
            self.canvas.rounded(min, size, 8.0, ink);
            self.hit(min, size, Control::Tile(i));
        }
        let x = RAIL + 104.0 + 11.0 * 40.0 + 10.0;
        if panel.can_forget {
            self.push_button(at(x, y + 2.0), "Forget what it learned", Control::Forget, panel);
        } else {
            self.say(
                &panel.learned,
                at(x, y + 25.0),
                t::SIZE_SMALL,
                Weight::Regular,
                Align::Left,
                t::TEXT_FAINT,
            );
        }
    }

    // The page with everything that can be switched off.

    fn extras(&mut self, panel: &Panel) {
        self.title("Extras", "Switch off whatever you don't want.");
        let l1 = panel.names.of(Button::L1);
        let wheel = format!("Hold {l1}: volume, music, screenshots, tabs and windows");
        let y = self.group(HEAD + 86.0, 6);
        let rows = [
            (Switch::Wheel, "Quick wheel", wheel.as_str()),
            (Switch::Swipes, "Very fast flicks", "Right stick up for open windows, down for the taskbar"),
            (Switch::Video, "Video controls", "While a video fills the screen: play, next and full screen"),
            (
                Switch::Gestures,
                "Touchpad gestures",
                "Two fingers: apart and together to zoom, sideways to go back",
            ),
            (
                Switch::Light,
                "Light shows the mode",
                "Blue moves, green writes, amber chooses, orange is battery low",
            ),
            (Switch::Rumble, "Rumble", "A soft tick when the pointer lands"),
        ];
        for (i, (switch, name, about)) in rows.into_iter().enumerate() {
            self.switch_row(y + i as f32 * ROW, (name, about), switch, panel);
        }
    }

    // Everything else.

    fn general(&mut self, panel: &Panel) {
        self.title("General", &panel.version);
        let mut y = self.group(HEAD + 86.0, 2);
        let rows = [
            (Switch::AutoStart, "Start with Windows", "It waits near the clock until you need it"),
            (Switch::Games, "Leave games alone", "The controller goes to the game while one is in front"),
        ];
        for (i, (switch, name, about)) in rows.into_iter().enumerate() {
            self.switch_row(y + i as f32 * ROW, (name, about), switch, panel);
        }
        y = self.group(y + 2.0 * ROW + 12.0, 3);
        let creeping = "Lay the controller on a table for three seconds";
        let rows = [
            ("Speak to type", panel.speech.as_str(), "Windows settings", Control::Speech),
            ("The pointer creeps by itself", creeping, "Measure", Control::HoldStill),
            ("Settings file", "Everything here as plain text, to copy or keep", "Open", Control::File),
        ];
        for (i, (name, about, label, control)) in rows.into_iter().enumerate() {
            let warns = control == Control::Speech && panel.speech_needs;
            self.words(y + i as f32 * ROW, name, about, if warns { t::AMBER } else { t::TEXT_SOFT });
            let width = self.canvas.text_width(label, t::SIZE_SMALL, Weight::Regular) + 28.0;
            let x = PANEL.0 - EDGE - 14.0 - width;
            self.push_button(at(x, y + i as f32 * ROW + 8.0), label, control, panel);
        }
        let about =
            "The app sends nothing anywhere. Speaking is part of Windows, and Microsoft turns it into text.";
        let at = at(RAIL + 12.0, y + 3.0 * ROW + 26.0);
        self.say(about, at, 13.0, Weight::Regular, Align::Left, t::TEXT_FAINT);
    }

    // Building blocks.

    /// One panel behind several rows.
    fn group(&mut self, y: f32, rows: usize) -> f32 {
        let (x, width) = (RAIL + 12.0, PANEL.0 - EDGE - RAIL - 12.0);
        self.canvas.rounded(at(x, y), at(width, rows as f32 * ROW), 12.0, t::PANEL);
        for i in 1..rows {
            self.canvas.rounded(at(x + 14.0, y + i as f32 * ROW), at(width - 28.0, 1.0), 0.0, t::KEY);
        }
        y
    }

    fn words(&mut self, y: f32, name: &str, about: &str, ink: Ink) {
        let x = RAIL + 26.0;
        self.say(name, at(x, y + 21.0), 16.0, Weight::Regular, Align::Left, t::TEXT);
        self.say(about, at(x, y + 39.0), 13.0, Weight::Regular, Align::Left, ink);
    }

    fn switch_row(&mut self, y: f32, (name, about): (&str, &str), switch: Switch, panel: &Panel) {
        self.words(y, name, about, t::TEXT_SOFT);
        let on = panel.switches.contains(&switch);
        self.switch(at(PANEL.0 - EDGE - 60.0, y + 12.0), on, Control::Switch(switch), panel);
    }

    fn switch(&mut self, min: Vec2, on: bool, control: Control, panel: &Panel) {
        let size = at(46.0, 26.0);
        let over = panel.over == Some(control);
        let ink = match (on, over) {
            (true, _) => t::ACCENT,
            (false, true) => t::TEXT_FAINT,
            (false, false) => t::KEY,
        };
        self.canvas.rounded(min, size, 13.0, ink);
        let knob = min + at(if on { 33.0 } else { 13.0 }, 13.0);
        self.canvas.dot(knob, 9.0, if on { t::ON_ACCENT } else { t::TEXT });
        self.hit(min, size, control);
    }

    fn slide_row(&mut self, y: f32, (name, about): (&str, &str), slide: Slide, panel: &Panel) {
        self.words(y, name, about, t::TEXT_SOFT);
        let Some((_, share, says)) = panel.slides.iter().find(|(s, ..)| *s == slide) else { return };
        let right = PANEL.0 - EDGE - 14.0;
        self.say(says, at(right, y + 30.0), t::SIZE_SMALL, Weight::Regular, Align::Right, t::TEXT);
        let (x, width) = (right - 78.0 - SLIDER, SLIDER);
        let share = share.clamp(0.0, 1.0);
        self.canvas.rounded(at(x, y + 23.0), at(width, 4.0), 2.0, t::KEY);
        self.canvas.rounded(at(x, y + 23.0), at((width * share).max(4.0), 4.0), 2.0, t::ACCENT);
        let over = panel.over == Some(Control::Slide(slide));
        self.canvas.dot(at(x + width * share, y + 25.0), if over { 10.0 } else { 8.5 }, t::TEXT);
        self.hit(at(x - 10.0, y + 11.0), at(width + 20.0, 28.0), Control::Slide(slide));
    }

    fn push_button(&mut self, min: Vec2, label: &str, control: Control, panel: &Panel) {
        let width = self.canvas.text_width(label, t::SIZE_SMALL, Weight::Regular) + 28.0;
        let size = at(width, 34.0);
        let over = panel.over == Some(control);
        self.canvas.rounded(min, size, 8.0, if over { t::TEXT_FAINT } else { t::KEY });
        self.say(label, min + at(14.0, 22.0), t::SIZE_SMALL, Weight::Regular, Align::Left, t::TEXT);
        self.hit(min, size, control);
    }
}

fn pad_used(pad: &Shown) -> bool {
    pad.buttons.has(Button::Touchpad) || pad.touches.iter().any(Option::is_some)
}

/// How long the sliders are.
const SLIDER: f32 = 260.0;

/// The place on a slider, 0 to 1, for a mouse at `x` within its [`Hit`].
#[must_use]
pub fn along_slider(area: Area, x: f32) -> f32 {
    // There is a little more to click on at both ends.
    let end = area.size().x * 10.0 / (SLIDER + 20.0);
    ((x - area.min.x - end) / (area.size().x - 2.0 * end)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::PadFamily;

    fn panel(page: Page) -> Panel {
        let layout = brain::Layout::default();
        Panel {
            page,
            names: ButtonNames(PadFamily::DualShock4),
            pad: Shown {
                name: Some("DualShock 4".into()),
                detail: "Bluetooth, battery 80 percent".into(),
                buttons: ButtonSet::EMPTY.with(Button::Top).with(Button::DpadLeft),
                sticks: [Vec2::ZERO, Vec2::new(0.7, -0.4)],
                triggers: [0.0, 0.6],
                ..Shown::default()
            },
            on: true,
            why_off: None,
            layout: layout.each().collect(),
            programs: vec!["Chrome".into(), "Vlc".into()],
            program: None,
            choosing: None,
            switches: vec![Switch::LockOn, Switch::Frame, Switch::Swipes, Switch::Rumble, Switch::Video],
            slides: vec![
                (Slide::Stickiness, 0.6, "60 %".into()),
                (Slide::Reach, 0.5, "1x".into()),
                (Slide::Swipe, 0.5, "1x".into()),
                (Slide::Pointer, 0.5, "1x".into()),
                (Slide::Scroll, 0.7, "1.9x".into()),
            ],
            learned: "Nothing learned yet".into(),
            can_forget: page == Page::Pointer,
            speech: "Ready. Press Triangle, then talk.".into(),
            speech_needs: false,
            tile: Some(3),
            over: Some(Control::Button(Button::R1)),
            focus: None,
            version: "Version 0.3.0".into(),
        }
    }

    /// Pages to look at: `cargo test -p screen panels -- --ignored`.
    #[test]
    #[ignore = "writes pictures"]
    fn panels() {
        let mut painter = PanelPainter::new().unwrap();
        let mut lost = panel(Page::Buttons);
        lost.pad = Shown::default();
        lost.program = Some(0);
        lost.on = false;
        let choosing = Panel { choosing: Some(Button::Top), ..panel(Page::Buttons) };
        let focus = Panel { focus: Some(Control::Slide(Slide::Reach)), ..panel(Page::Pointer) };
        let all = [
            panel(Page::Buttons),
            panel(Page::Pointer),
            panel(Page::Extras),
            panel(Page::General),
            choosing,
            lost,
            focus,
        ];
        for (i, shown) in all.iter().enumerate() {
            painter.draw(1470, 990, shown);
            std::fs::write(format!("/tmp/panel{i}.png"), painter.canvas().png().unwrap()).unwrap();
        }
    }

    #[test]
    fn controls_are_inside_the_window_and_never_on_top_of_each_other() {
        let mut painter = PanelPainter::new().unwrap();
        let choosing = Panel { choosing: Some(Button::Top), ..panel(Page::Buttons) };
        for shown in
            [panel(Page::Buttons), panel(Page::Pointer), panel(Page::Extras), panel(Page::General), choosing]
        {
            for (width, height) in [(980, 660), (1470, 990), (700, 600)] {
                let hits = painter.draw(width, height, &shown);
                assert!(hits.len() >= 9, "{:?}", shown.page);
                let all = Area::new(0.0, 0.0, width as f32, height as f32);
                for (i, a) in hits.iter().enumerate() {
                    assert!(all.contains(a.area.min) && all.contains(a.area.max), "{:?}", a.control);
                    for b in &hits[i + 1..] {
                        let apart = a.area.max.x <= b.area.min.x
                            || b.area.max.x <= a.area.min.x
                            || a.area.max.y <= b.area.min.y
                            || b.area.max.y <= a.area.min.y;
                        assert!(apart, "{:?} and {:?} on {:?}", a.control, b.control, shown.page);
                    }
                }
            }
        }
    }

    #[test]
    fn every_changeable_button_and_every_action_can_be_clicked() {
        let mut painter = PanelPainter::new().unwrap();
        let has = |hits: &[Hit], control| hits.iter().any(|h| h.control == control);
        let hits = painter.draw(980, 660, &panel(Page::Buttons));
        assert!(brain::Layout::BUTTONS.into_iter().all(|b| has(&hits, Control::Button(b))));
        let choosing = Panel { choosing: Some(Button::Top), ..panel(Page::Buttons) };
        let hits = painter.draw(980, 660, &choosing);
        assert!(Does::ALL.into_iter().all(|d| has(&hits, Control::Does(d))));
    }

    #[test]
    fn a_slider_follows_the_mouse_from_end_to_end() {
        let mut painter = PanelPainter::new().unwrap();
        let hits = painter.draw(1960, 1320, &panel(Page::Pointer));
        let area = hits.iter().find(|h| h.control == Control::Slide(Slide::Reach)).unwrap().area;
        assert_eq!((along_slider(area, area.min.x), along_slider(area, area.max.x)), (0.0, 1.0));
        assert!((along_slider(area, area.middle().x) - 0.5).abs() < 0.001);
    }
}
