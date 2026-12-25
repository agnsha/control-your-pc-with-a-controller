//! The settings file: plain text, one setting a line.

use brain::{Chord, Does, Layout, Preferences, Shortcut};
use model::Button;
use model::tuning::typing;
use screen::Look;
use std::collections::BTreeMap;
use std::path::Path;
use support::Flip;

/// What counts at this moment, in the program that is in front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Speeds, and whether the pointer locks on.
    pub brain: Preferences,
    /// Aiming the other way round.
    pub flip: Flip,
    /// Ticks and buzzes.
    pub rumble: bool,
    /// Switch off by itself while a game is in front.
    pub leave_games_alone: bool,
    /// A thin frame around the thing the pointer goes to.
    pub frame: bool,
    /// Other buttons while a video fills the screen.
    pub video: bool,
    /// Clicks of the real mouse teach what the person clicks.
    pub learn_mouse: bool,
    /// The light on the controller has the colour of the mode.
    pub light: bool,
    /// The light goes out while the controller lies still.
    pub sleep_light: bool,
    /// The app's window is light or dark.
    pub look: Look,
    /// Things fade and do not slide.
    pub calm: bool,
    /// The guide of the first start was seen.
    pub guide_seen: bool,
    /// The person knows that Steam reads controllers too.
    pub steam_known: bool,
    /// Sounds such as "um" are left out of what is dictated.
    pub no_fillers: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            brain: Preferences::default(),
            flip: Flip::Off,
            rumble: true,
            leave_games_alone: true,
            frame: true,
            video: false,
            learn_mouse: false,
            light: true,
            sleep_light: false,
            look: Look::Auto,
            calm: false,
            guide_seen: false,
            steam_known: false,
            no_fillers: false,
        }
    }
}

/// Everything the person has set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    /// What counts everywhere.
    pub usual: Settings,
    /// What is different in some programs, by the name of their file.
    pub programs: BTreeMap<String, Own>,
    /// What the shortcuts that open something open.
    pub opens: [Option<String>; 8],
    /// Names and other words that the person often says.
    pub words: String,
}

/// What is different in one program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    /// Locking on to buttons.
    pub lock_on: Option<bool>,
    /// Buttons that do something else here.
    pub buttons: Vec<(Button, Does)>,
    /// Second jobs that are different here.
    pub holds: Vec<(Button, Does)>,
}

/// In the file since version 1. Files from before get the calm start too.
const MADE_FOR: &str = "made for version";

/// The line with the words the person often says.
const WORDS: &str = "your words";
/// Letters of them that are used. A longer hint only makes writing slower.
const MOST_WORDS: usize = 300;

/// Slowest and fastest that can be set, times the usual speed.
pub const SPEEDS: std::ops::RangeInclusive<f32> = 0.2..=5.0;
/// Least and most that can be set, in percent.
pub const PERCENT: std::ops::RangeInclusive<f32> = 0.0..=100.0;
/// Programs that can have their own settings.
const PROGRAMS: usize = 200;

/// What the slices of the quick wheel are called in the file, from the top.
const SLICES: [&str; 8] = [
    "wheel up",
    "wheel up right",
    "wheel right",
    "wheel down right",
    "wheel down",
    "wheel down left",
    "wheel left",
    "wheel up left",
];

/// What does not count in a file from before version 1.
const BEGINS_ANEW: [&str; 9] = [
    "stickiness",
    "jump distance",
    "pointer speed",
    "speed of a very fast flick",
    "fast flicks up and down",
    "quick wheel",
    "touchpad gestures",
    "video controls",
    "scroll speed",
];

const LOOKS: [Look; 3] = [Look::Auto, Look::Light, Look::Dark];

const fn look_name(look: Look) -> &'static str {
    match look {
        Look::Auto => "like windows",
        Look::Light => "light",
        Look::Dark => "dark",
    }
}

/// What a button is called in the file, whatever is printed on it.
const fn place(button: Button) -> &'static str {
    match button {
        Button::Bottom => "bottom button",
        Button::Right => "right button",
        Button::Left => "left button",
        Button::Top => "top button",
        Button::R1 => "right shoulder",
        Button::LeftStick => "left stick press",
        Button::RightStick => "right stick press",
        Button::Share => "share",
        Button::Options => "options",
        Button::Home => "home button",
        Button::L1
        | Button::Up
        | Button::Down
        | Button::DpadLeft
        | Button::DpadRight
        | Button::Touchpad
        | Button::Mute => "",
    }
}

/// What the line of a shortcut begins with, before its number.
const SHORTCUT: &str = "shortcut ";
/// What comes before an address or a file.
const OPEN: &str = "open ";

/// May this be opened? A web address, or a file by its full path on this PC.
/// Nothing else, so that no other program can be told what to do.
#[must_use]
pub fn may_open(target: &str) -> Open {
    let lower = target.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) {
        let odd = |c: char| c.is_whitespace() || c.is_control() || c == '"';
        return if rest.is_empty() || rest.contains(odd) { Open::Refused } else { Open::Fine };
    }
    let path = Path::new(target);
    // Not a file of another PC, which would have to be fetched.
    if !path.is_absolute() || target.starts_with(r"\\") || target.starts_with("//") {
        Open::Refused
    } else if path.is_file() {
        Open::Fine
    } else {
        Open::Missing
    }
}

/// What [`may_open`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// It can be opened.
    Fine,
    /// A full path to a file that is not there at the moment.
    Missing,
    /// Not something that is opened.
    Refused,
}

/// What the line for a button's second job begins with.
const HOLD: &str = "hold ";

/// The button of a line, and whether the line is about holding it.
fn job_at(name: &str) -> Option<(Button, bool)> {
    let held = name.strip_prefix(HOLD);
    button_at(held.unwrap_or(name)).map(|button| (button, held.is_some()))
}

fn button_at(name: &str) -> Option<Button> {
    Layout::BUTTONS.into_iter().find(|b| place(*b) == name)
}

const fn on(yes: bool) -> &'static str {
    if yes { "on" } else { "off" }
}

fn switch(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

fn number(value: &str, allowed: std::ops::RangeInclusive<f32>) -> Option<f32> {
    // Some languages write 1,5 for 1.5.
    value.replace(',', ".").parse().ok().filter(|v| allowed.contains(v))
}

impl Choices {
    /// What counts while this program is in front, with a video that fills the
    /// screen or without.
    #[must_use]
    pub fn within(&self, program: &str, video: bool) -> Settings {
        let mut settings = self.usual;
        if video && settings.video {
            settings.brain.layout = settings.brain.layout.for_video();
        }
        if let Some(own) = self.programs.get(program) {
            settings.brain.lock_on = own.lock_on.unwrap_or(settings.brain.lock_on);
            own.buttons.iter().for_each(|(button, does)| settings.brain.layout.set(*button, *does));
            own.holds.iter().for_each(|(button, does)| settings.brain.layout.set_held(*button, *does));
        }
        settings
    }

    /// Changes what a button does, everywhere or in one program.
    pub fn set_button(&mut self, program: Option<&str>, button: Button, does: Does) {
        let Some(program) = program else {
            self.usual.brain.layout.set(button, does);
            return;
        };
        let own = self.programs.entry(program.to_owned()).or_default();
        own.buttons.retain(|(b, _)| *b != button);
        // The same as everywhere is nothing of its own.
        if self.usual.brain.layout.of(button) != does {
            own.buttons.push((button, does));
        }
        if *own == Own::default() {
            self.programs.remove(program);
        }
    }

    /// Gives a button a second job for when it is held, everywhere or in one
    /// program. `Nothing` takes it away.
    pub fn set_hold(&mut self, program: Option<&str>, button: Button, does: Does) {
        let Some(program) = program else {
            self.usual.brain.layout.set_held(button, does);
            return;
        };
        let own = self.programs.entry(program.to_owned()).or_default();
        own.holds.retain(|(b, _)| *b != button);
        if self.usual.brain.layout.held(button) != does {
            own.holds.push((button, does));
        }
        if *own == Own::default() {
            self.programs.remove(program);
        }
    }

    /// The words of a shortcut, as in the file.
    #[must_use]
    pub fn shortcut(&self, which: usize) -> String {
        match self.usual.brain.shortcuts.get(which) {
            Some(Shortcut::Keys(chord)) => chord.name(),
            Some(Shortcut::Open) => {
                let target = self.opens.get(which).and_then(Option::as_deref);
                target.map_or_else(|| "nothing".to_owned(), |target| format!("{OPEN}{target}"))
            }
            Some(Shortcut::Unset) | None => "nothing".to_owned(),
        }
    }

    /// Takes the line of a shortcut. `None` when something is wrong with it.
    fn take_shortcut(&mut self, number: &str, value: &str) -> Option<()> {
        let which = number.parse::<usize>().ok()?.checked_sub(1)?;
        let slot = self.usual.brain.shortcuts.get_mut(which)?;
        let target = self.opens.get_mut(which)?;
        if let Some((word, rest)) = value.split_at_checked(OPEN.len())
            && word.eq_ignore_ascii_case(OPEN)
        {
            // Windows' "Copy as path" puts quotes around it.
            let rest = rest.trim().trim_matches('"');
            let found = may_open(rest);
            if found == Open::Refused {
                return None;
            }
            (*slot, *target) = (Shortcut::Open, Some(rest.to_owned()));
            // A missing file stays written down, and is still told about.
            return (found == Open::Fine).then_some(());
        }
        let keys = if value.eq_ignore_ascii_case("nothing") {
            Shortcut::Unset
        } else {
            Shortcut::Keys(Chord::parse(value)?)
        };
        (*slot, *target) = (keys, None);
        Some(())
    }

    /// Writes the file.
    #[must_use]
    pub fn to_text(&self) -> String {
        let (all, brain) = (&self.usual, &self.usual.brain);
        let percent = |share: f32| (share * 100.0).round();
        let mut lines = vec![
            "Settings of the controller app. The app's window changes them too.".to_owned(),
            "Save this file and they count at once.".to_owned(),
            format!("{MADE_FOR} = 1"),
            String::new(),
            format!("lock on to buttons = {}", on(brain.lock_on)),
            format!("frame around the button = {}", on(all.frame)),
            format!("show the next move = {}", on(brain.next)),
            String::new(),
            "Extras. All of them can stay off.".to_owned(),
            format!("arrows hop between buttons = {}", on(brain.hop)),
            format!("gliding pages = {}", on(brain.glide)),
            format!("shake to find the pointer = {}", on(brain.find)),
            format!("fast flicks up and down = {}", on(brain.swipes)),
            format!("quick wheel = {}", on(brain.wheel)),
            format!("touchpad gestures = {}", on(brain.gestures)),
            format!("video controls = {}", on(all.video)),
            format!("learn from the mouse = {}", on(all.learn_mouse)),
            format!("light sleeps = {}", on(all.sleep_light)),
            format!("light shows the mode = {}", on(all.light)),
            String::new(),
            "From 0 to 100. More helps earlier when the pointer stops beside a button.".to_owned(),
            format!("magnet = {}", percent(brain.magnet)),
            String::new(),
            "1 is the usual speed or distance, 2 is twice as much.".to_owned(),
            format!("jump distance = {}", brain.reach),
            format!("speed of a very fast flick = {}", brain.swipe_speed),
            format!("pointer speed = {}", brain.pointer_speed),
            format!("scroll speed = {}", brain.scroll_speed),
            String::new(),
            format!("rumble = {}", on(all.rumble)),
            format!("leave games alone = {}", on(all.leave_games_alone)),
            String::new(),
            "Speak to type: this pc (needs the download) or windows.".to_owned(),
            format!("speak with = {}", if brain.own_voice { "this pc" } else { "windows" }),
            format!("leave out um and uh = {}", on(all.no_fillers)),
            "Names and other words you often say, for speaking on this PC:".to_owned(),
            format!("{WORDS} = {}", self.words),
            String::new(),
            "The window: like windows, light or dark.".to_owned(),
            format!("look = {}", look_name(all.look)),
            format!("less movement = {}", on(all.calm)),
            format!("guide seen = {}", on(all.guide_seen)),
            format!("knows about steam = {}", on(all.steam_known)),
            String::new(),
            "What the buttons do. Any of these:".to_owned(),
        ];
        let names: Vec<&str> = Does::ALL.iter().map(|d| d.name()).collect();
        lines.extend(names.chunks(6).map(|some| format!("  {}", some.join("; "))));
        lines.extend(brain.layout.each().map(|(b, does)| format!("{} = {}", place(b), does.name())));
        lines.push(
            "A button can do a second thing when it is held: begin the line with \"hold \".".to_owned(),
        );
        // All nine, so that a line that is changed back counts.
        lines.extend(
            brain.layout.each_held().map(|(b, does)| format!("{HOLD}{} = {}", place(b), does.name())),
        );
        lines.push(String::new());
        lines.push("Your own shortcuts, for buttons and the wheel: keys like Ctrl+Shift+T,".to_owned());
        lines.push("or the word open and then a web address or the full path of a file.".to_owned());
        lines.extend(
            (0..brain.shortcuts.len()).map(|i| format!("{SHORTCUT}{} = {}", i + 1, self.shortcut(i))),
        );
        lines.push(String::new());
        lines.push("The slices of the quick wheel, clockwise.".to_owned());
        lines.extend(SLICES.iter().zip(brain.slices).map(|(name, does)| format!("{name} = {}", does.name())));
        lines.extend([
            String::new(),
            "For one program only, begin the line with its name, like \"in chrome.exe:\".".to_owned(),
        ]);
        for (program, own) in &self.programs {
            lines.extend(own.lock_on.map(|yes| format!("in {program}: lock on to buttons = {}", on(yes))));
            let buttons = own.buttons.iter();
            lines.extend(buttons.map(|(b, does)| format!("in {program}: {} = {}", place(*b), does.name())));
            let holds = own.holds.iter();
            lines.extend(
                holds.map(|(b, does)| format!("in {program}: {HOLD}{} = {}", place(*b), does.name())),
            );
        }
        lines.extend([
            String::new(),
            "Only for the app's own keyboard, if a button opens it.".to_owned(),
            format!("The first one goes from 1 to {}.", typing::DEGREES_PER_KEY.len()),
            format!("aim speed when typing = {}", brain.aim_speed + 1),
            "off, left-right, up-down or both:".to_owned(),
            format!("flip aiming = {}", all.flip.name()),
            String::new(),
        ]);
        lines.join("\r\n")
    }

    /// Reads the file. Lines without "=" are only words. Settings that are
    /// missing or make no sense keep their last good value, and the numbers of
    /// wrong lines are returned. For single programs only what is there
    /// counts.
    #[must_use]
    pub fn from_text(text: &str, last_good: &Self) -> (Self, Vec<usize>) {
        let mut all = Self {
            usual: last_good.usual,
            programs: BTreeMap::new(),
            opens: last_good.opens.clone(),
            words: last_good.words.clone(),
        };
        let is_line = |line: &str| line.trim_start().to_lowercase().starts_with(MADE_FOR);
        let old =
            !text.lines().any(is_line) && text.to_lowercase().lines().any(|l| l.contains("stickiness ="));
        let wrong = text
            .lines()
            .enumerate()
            .filter_map(|(i, line)| {
                line.split_once('=').map(|(name, value)| (i, name.trim().to_lowercase(), value.trim()))
            })
            .filter(|(_, name, value)| {
                // Names, addresses and paths keep their capital letters.
                if name == WORDS {
                    all.words = value.chars().take(MOST_WORDS).collect();
                    return false;
                }
                if let Some(number) = name.strip_prefix(SHORTCUT) {
                    return all.take_shortcut(number.trim(), value).is_none();
                }
                let value = &value.to_lowercase();
                match name.strip_prefix("in ").and_then(|rest| rest.split_once(':')) {
                    Some((program, name)) => all.take_own(program.trim(), name.trim(), value),
                    // Version 1 moves the pointer in another way and starts
                    // out calm, so these begin anew.
                    None if old && BEGINS_ANEW.contains(&name.as_str()) => Some(()),
                    None => all.usual.take(name, value),
                }
                .is_none()
            })
            .map(|(i, ..)| i + 1)
            .collect();
        (all, wrong)
    }

    /// Changes a slice of the quick wheel.
    pub fn set_slice(&mut self, slice: usize, does: Does) {
        if let Some(place) = self.usual.brain.slices.get_mut(slice) {
            *place = does;
        }
    }

    fn take_own(&mut self, program: &str, name: &str, value: &str) -> Option<()> {
        if program.is_empty() || (self.programs.len() >= PROGRAMS && !self.programs.contains_key(program)) {
            return None;
        }
        if name == "lock on to buttons" {
            let yes = switch(value)?;
            self.programs.entry(program.to_owned()).or_default().lock_on = Some(yes);
        } else {
            let ((button, held), does) = (job_at(name)?, Does::named(value)?);
            let own = self.programs.entry(program.to_owned()).or_default();
            let jobs = if held { &mut own.holds } else { &mut own.buttons };
            jobs.retain(|(b, _)| *b != button);
            jobs.push((button, does));
        }
        Some(())
    }
}

/// What would change if shared buttons were used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Lines that the app knows. None means that this was something else.
    pub known: usize,
    /// Buttons, second jobs, slices of the wheel and shortcuts that differ.
    pub differ: [usize; 4],
}

impl Changes {
    /// In words, for the question whether to use them.
    #[must_use]
    pub fn in_words(&self) -> String {
        if self.known == 0 {
            return "There are no buttons of this app on the clipboard.".to_owned();
        }
        let kinds = [
            ("button", "buttons"),
            ("held button", "held buttons"),
            ("wheel slice", "wheel slices"),
            ("shortcut", "shortcuts"),
        ];
        let parts: Vec<String> = self
            .differ
            .into_iter()
            .zip(kinds)
            .filter(|(n, _)| *n > 0)
            .map(|(n, (one, more))| format!("{n} {}", if n == 1 { one } else { more }))
            .collect();
        if parts.is_empty() {
            "They are the same as yours. Nothing would change.".to_owned()
        } else {
            format!("This changes {}.", parts.join(", "))
        }
    }
}

impl Choices {
    /// The buttons, second jobs, wheel and key shortcuts as lines to give to
    /// somebody. Nothing that opens anything, and no names of programs.
    #[must_use]
    pub fn share_text(&self) -> String {
        let brain = &self.usual.brain;
        let mut lines = vec!["My buttons for the controller app.".to_owned()];
        lines.extend(brain.layout.each().map(|(b, does)| format!("{} = {}", place(b), does.name())));
        lines.extend(
            brain.layout.each_held().map(|(b, does)| format!("{HOLD}{} = {}", place(b), does.name())),
        );
        lines.extend(SLICES.iter().zip(brain.slices).map(|(name, does)| format!("{name} = {}", does.name())));
        lines.extend(brain.shortcuts.iter().enumerate().filter_map(|(i, shortcut)| match shortcut {
            Shortcut::Keys(chord) => Some(format!("{SHORTCUT}{} = {}", i + 1, chord.name())),
            Shortcut::Open | Shortcut::Unset => None,
        }));
        lines.join("\r\n")
    }

    /// These choices with shared lines taken over, and what that changes. Only
    /// lines about buttons, the wheel and key shortcuts count. A line that
    /// opens something is never taken.
    #[must_use]
    pub fn with_shared(&self, text: &str) -> (Self, Changes) {
        let mut all = self.clone();
        let mut known = 0;
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let (name, value) = (name.trim().to_lowercase(), value.trim());
            let brain = &mut all.usual.brain;
            let taken = if let Some(number) = name.strip_prefix(SHORTCUT) {
                let which = number.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                match (which, Chord::parse(value)) {
                    (Some(which), Some(chord)) if which < all.opens.len() => {
                        if let (Some(slot), Some(open)) =
                            (brain.shortcuts.get_mut(which), all.opens.get_mut(which))
                        {
                            (*slot, *open) = (Shortcut::Keys(chord), None);
                        }
                        true
                    }
                    _ => false,
                }
            } else if let Some(does) = Does::named(value) {
                if let Some(slice) = SLICES.iter().position(|s| *s == name) {
                    all.set_slice(slice, does);
                    true
                } else if let Some((button, held)) = job_at(&name) {
                    if held {
                        brain.layout.set_held(button, does);
                    } else {
                        brain.layout.set(button, does);
                    }
                    true
                } else {
                    false
                }
            } else {
                false
            };
            known += usize::from(taken);
        }
        let (old, new) = (&self.usual.brain, &all.usual.brain);
        let differ = |pairs: Vec<bool>| pairs.into_iter().filter(|d| *d).count();
        let differ = [
            differ(old.layout.each().zip(new.layout.each()).map(|(a, b)| a != b).collect()),
            differ(old.layout.each_held().zip(new.layout.each_held()).map(|(a, b)| a != b).collect()),
            differ(old.slices.iter().zip(&new.slices).map(|(a, b)| a != b).collect()),
            differ((0..8).map(|i| self.shortcut(i) != all.shortcut(i)).collect()),
        ];
        (all, Changes { known, differ })
    }
}

impl Settings {
    fn take(&mut self, name: &str, value: &str) -> Option<()> {
        match name {
            "lock on to buttons" => self.brain.lock_on = switch(value)?,
            "frame around the button" => self.frame = switch(value)?,
            "show the next move" => self.brain.next = switch(value)?,
            "fast flicks up and down" => self.brain.swipes = switch(value)?,
            "quick wheel" => self.brain.wheel = switch(value)?,
            "touchpad gestures" => self.brain.gestures = switch(value)?,
            "video controls" => self.video = switch(value)?,
            "learn from the mouse" => self.learn_mouse = switch(value)?,
            "light shows the mode" => self.light = switch(value)?,
            "light sleeps" => self.sleep_light = switch(value)?,
            "arrows hop between buttons" => self.brain.hop = switch(value)?,
            "gliding pages" => self.brain.glide = switch(value)?,
            "shake to find the pointer" => self.brain.find = switch(value)?,
            "look" => self.look = LOOKS.into_iter().find(|l| look_name(*l) == value)?,
            "less movement" => self.calm = switch(value)?,
            "guide seen" => self.guide_seen = switch(value)?,
            "knows about steam" => self.steam_known = switch(value)?,
            "made for version" => number(value, 1.0..=1_000.0).map(drop)?,
            "magnet" => self.brain.magnet = number(value, PERCENT)? / 100.0,
            "jump distance" => self.brain.reach = number(value, SPEEDS)?,
            "speed of a very fast flick" => self.brain.swipe_speed = number(value, SPEEDS)?,
            "pointer speed" => self.brain.pointer_speed = number(value, SPEEDS)?,
            "scroll speed" => self.brain.scroll_speed = number(value, SPEEDS)?,
            "aim speed when typing" => {
                let speeds = 1..=typing::DEGREES_PER_KEY.len();
                self.brain.aim_speed = value.parse().ok().filter(|v| speeds.contains(v))? - 1;
            }
            "flip aiming" => self.flip = Flip::ALL.into_iter().find(|f| f.name() == value)?,
            "rumble" => self.rumble = switch(value)?,
            "leave games alone" => self.leave_games_alone = switch(value)?,
            "leave out um and uh" => self.no_fillers = switch(value)?,
            "speak with" => {
                self.brain.own_voice = match value {
                    "this pc" => true,
                    "windows" => false,
                    _ => return None,
                }
            }
            _ => {
                let does = Does::named(value);
                if let Some(slice) = SLICES.iter().position(|slice| *slice == name) {
                    *self.brain.slices.get_mut(slice)? = does?;
                } else {
                    match job_at(name)? {
                        (button, false) => self.brain.layout.set(button, does?),
                        (button, true) => self.brain.layout.set_held(button, does?),
                    }
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Choices, Vec<usize>) {
        Choices::from_text(text, &Choices::default())
    }

    #[test]
    fn settings_read_back_as_they_were_written() {
        let mut layout = Layout::default();
        layout.set(Button::Top, Does::Keyboard);
        layout.set(Button::Share, Does::Nothing);
        layout.set_held(Button::Top, Does::Paste);
        let usual = Settings {
            no_fillers: true,
            brain: Preferences {
                aim_speed: 4,
                lock_on: false,
                pointer_speed: 1.25,
                scroll_speed: 0.5,
                magnet: 0.35,
                reach: 1.5,
                swipes: true,
                swipe_speed: 0.7,
                wheel: true,
                slices: [
                    Does::Laser,
                    Does::Copy,
                    Does::Paste,
                    Does::Undo,
                    Does::Carry,
                    Does::Tab,
                    Does::Mute,
                    Does::Nothing,
                ],
                gestures: true,
                hop: true,
                glide: true,
                find: true,
                own_voice: true,
                next: false,
                layout,
                shortcuts: {
                    let mut all = [Shortcut::Unset; 8];
                    all[0] = Chord::parse("Ctrl+=").map_or(Shortcut::Unset, Shortcut::Keys);
                    all[1] = Shortcut::Open;
                    all
                },
            },
            flip: Flip::Both,
            rumble: false,
            leave_games_alone: false,
            frame: false,
            video: true,
            learn_mouse: true,
            light: false,
            sleep_light: true,
            look: Look::Dark,
            calm: true,
            guide_seen: true,
            steam_known: true,
        };
        let mut opens: [Option<String>; 8] = Default::default();
        opens[1] = Some("https://example.com/A?b=C".to_owned());
        let mut choices =
            Choices { usual, programs: BTreeMap::new(), opens, words: "Shaw, Cypwac".to_owned() };
        choices.set_button(Some("chrome.exe"), Button::Top, Does::Refresh);
        choices.set_hold(Some("chrome.exe"), Button::Top, Does::Nothing);
        choices.set_hold(Some("chrome.exe"), Button::R1, Does::Copy);
        choices
            .programs
            .insert("game.exe".into(), Own { lock_on: Some(true), buttons: vec![], holds: vec![] });
        assert_eq!(read(&choices.to_text()), (choices.clone(), vec![]));
        assert_eq!(
            Choices::from_text(&Choices::default().to_text(), &choices),
            (Choices::default(), vec![]),
            "programs that are gone from the file are gone"
        );
    }

    #[test]
    fn the_file_of_the_version_before_still_counts() {
        let text = "lock on to buttons = off\r\npointer speed = 1.5\r\nscroll speed = 1\r\n\r\n\
            aim speed when typing = 3\r\nflip aiming = off\r\nrumble = on\r\nleave games alone = on\r\n";
        let (choices, wrong) = read(text);
        assert_eq!(wrong, Vec::<usize>::new());
        assert!(!choices.usual.brain.lock_on);
        assert_eq!(choices.usual.brain.layout, Layout::default(), "the top button now speaks");
    }

    #[test]
    fn a_file_of_version_0_3_keeps_its_buttons_and_starts_calm() {
        let text = "lock on to buttons = on\r\nframe around the button = off\r\nfast flicks up and down = on\r\n\
            quick wheel = on\r\ntouchpad gestures = on\r\nvideo controls = on\r\nstickiness = 50\r\n\
            jump distance = 3\r\npointer speed = 0.4\r\nrumble = off\r\ntop button = Paste\r\n\
            in chrome.exe: top button = Refresh\r\n";
        let (choices, wrong) = read(text);
        assert_eq!(wrong, Vec::<usize>::new());
        let (all, brain) = (&choices.usual, &choices.usual.brain);
        assert!(!brain.swipes && !brain.wheel && !brain.gestures && !all.video, "calm");
        assert_eq!(
            (brain.reach, brain.pointer_speed, brain.magnet),
            (1.0, 1.0, Preferences::default().magnet)
        );
        assert!(!all.frame && !all.rumble && !all.guide_seen);
        assert_eq!(brain.layout.of(Button::Top), Does::Paste);
        assert_eq!(choices.within("chrome.exe", false).brain.layout.of(Button::Top), Does::Refresh);
        // Written once, it is a file of this version.
        let mut chosen = choices;
        chosen.usual.brain.wheel = true;
        assert!(read(&chosen.to_text()).0.usual.brain.wheel);
    }

    #[test]
    fn a_program_changes_only_what_is_its_own() {
        let (choices, wrong) =
            read("rumble = off\nIn Chrome.exe: Top button = Enter\nin chrome.exe: lock on to buttons = off");
        assert_eq!(wrong, Vec::<usize>::new());
        let there = choices.within("chrome.exe", false);
        assert_eq!(there.brain.layout.of(Button::Top), Does::Enter);
        assert_eq!(there.brain.layout.of(Button::Bottom), Does::Click);
        assert!(!there.brain.lock_on && !there.rumble);
        assert_eq!(choices.within("notepad.exe", false), choices.usual);
        assert_eq!(read("in : top button = enter\nin a.exe: top button = fly").1, [1, 2]);
    }

    #[test]
    fn a_video_has_its_own_buttons_unless_the_program_says_otherwise() {
        let (mut choices, _) = read("video controls = on\nin vlc.exe: bottom button = click");
        let play = |c: &Choices, program: &str| c.within(program, true).brain.layout.of(Button::Bottom);
        assert_eq!(play(&choices, "chrome.exe"), Does::PlayPause);
        assert_eq!(play(&choices, "vlc.exe"), Does::Click);
        choices.usual.video = false;
        assert_eq!(play(&choices, "chrome.exe"), Does::Click);
    }

    #[test]
    fn a_held_button_has_its_own_line_everywhere_and_in_a_program() {
        let (choices, wrong) =
            read("hold top button = Paste\nin a.exe: hold top button = Copy\nhold l9 = Copy");
        assert_eq!(wrong, [3]);
        assert_eq!(choices.usual.brain.layout.held(Button::Top), Does::Paste);
        assert_eq!(choices.usual.brain.layout.of(Button::Top), Does::Speak);
        assert_eq!(choices.within("a.exe", false).brain.layout.held(Button::Top), Does::Copy);
        assert_eq!(Choices::default().usual.brain.layout.held(Button::Top), Does::Nothing);
    }

    #[test]
    fn only_web_addresses_and_files_that_exist_are_opened() {
        for fine in ["https://example.com", "HTTP://a.b/c?d=e", env!("CARGO_MANIFEST_DIR")] {
            assert_ne!(may_open(fine), Open::Refused, "{fine}");
        }
        for refused in
            ["cmd", "calc.exe /k x", "file:///c:/x", "ms-settings:", "https://", "https://a b", r"\\pc\x"]
        {
            assert_eq!(may_open(refused), Open::Refused, "{refused}");
        }
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let text = format!(
            "Shortcut 1 = Open \"{file}\"\nshortcut 2 = open notepad\nshortcut 3 = Ctrl+Q+\nshortcut 9 = F1"
        );
        let (choices, wrong) = read(&text);
        assert_eq!(wrong, [2, 3, 4]);
        assert_eq!(choices.shortcut(0), format!("open {file}"), "the capital letters stay");
        assert_eq!(choices.shortcut(1), "nothing");
        let (gone, wrong) = read(&format!("shortcut 1 = open {file}.gone"));
        assert_eq!((gone.shortcut(0), wrong), (format!("open {file}.gone"), vec![1]), "kept, and told");
    }

    #[test]
    fn shared_buttons_arrive_and_never_bring_anything_to_open() {
        let (theirs, wrong) = read(
            "top button = Paste\nhold share = Copy\nwheel up = Mute\nshortcut 2 = Ctrl+K\nshortcut 3 = open https://a.example",
        );
        assert_eq!(wrong, Vec::<usize>::new());
        let text = theirs.share_text();
        assert!(!text.contains("open"), "{text}");
        let (mine, _) = read("shortcut 3 = open https://mine.example");
        let (after, changes) = mine.with_shared(&text);
        assert_eq!(changes.differ, [1, 1, 1, 1]);
        assert_eq!(after.usual.brain.layout, theirs.usual.brain.layout);
        assert_eq!(after.shortcut(2), "open https://mine.example", "mine stays");
        let (after, changes) =
            mine.with_shared("shortcut 1 = open https://evil.example\nrumble = off\nhello");
        assert_eq!((after, changes.known), (mine, 0));
    }

    #[test]
    fn a_button_set_back_to_the_usual_leaves_nothing_behind() {
        let mut choices = Choices::default();
        choices.set_button(Some("a.exe"), Button::Top, Does::Enter);
        assert_eq!(choices.programs.len(), 1);
        choices.set_button(Some("a.exe"), Button::Top, Does::Speak);
        assert_eq!(choices, Choices::default());
        choices.set_button(None, Button::Top, Does::Enter);
        assert_eq!(choices.within("a.exe", false).brain.layout.of(Button::Top), Does::Enter);
    }

    #[test]
    fn a_mistake_keeps_the_last_good_value() {
        let mut slow = Choices::default();
        slow.usual.brain.pointer_speed = 0.5;
        assert_eq!(Choices::from_text("pointer speed = fast", &slow), (slow.clone(), vec![1]));
        assert_eq!(Choices::from_text("", &slow), (slow, vec![]));
    }

    #[test]
    fn a_wrong_line_is_named_and_the_rest_still_counts() {
        let text = "hello\npointer speed = 900\nscroll speed = 1,5\nrumble = perhaps\naim speed when typing = 0\nx = 1";
        let (choices, wrong) = read(text);
        assert_eq!(choices.usual.brain.scroll_speed, 1.5);
        let usual = Settings { brain: choices.usual.brain, ..Settings::default() };
        assert_eq!(choices, Choices { usual, ..Choices::default() });
        assert_eq!(wrong, [2, 4, 5, 6]);
    }

    #[test]
    fn capital_letters_make_no_difference() {
        let (choices, wrong) = read("Rumble = Off\nFLIP AIMING = Both");
        assert_eq!((choices.usual.rumble, choices.usual.flip, wrong), (false, Flip::Both, vec![]));
    }
}
