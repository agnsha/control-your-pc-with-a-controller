//! A person's own shortcuts: keys pressed together, or something to open.

use model::{Action, PcKey};

/// What one of the eight shortcuts does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shortcut {
    /// Nothing yet.
    #[default]
    Unset,
    /// Keys pressed together.
    Keys(Chord),
    /// A web page or a file. Only the settings know which.
    Open,
}

/// The keys that can be held around another one, in the order they are
/// written and pressed.
const HELD: [(&str, PcKey); 4] =
    [("Ctrl", PcKey::Ctrl), ("Shift", PcKey::Shift), ("Alt", PcKey::Alt), ("Win", PcKey::Windows)];

/// Keys with a name of their own.
const NAMED: [(&str, PcKey); 18] = [
    ("Enter", PcKey::Enter),
    ("Esc", PcKey::Escape),
    ("Tab", PcKey::Tab),
    ("Space", PcKey::Vk(0x20)),
    ("Delete", PcKey::Vk(0x2E)),
    ("Backspace", PcKey::Backspace),
    ("Home", PcKey::Vk(0x24)),
    ("End", PcKey::Vk(0x23)),
    ("PageUp", PcKey::PageUp),
    ("PageDown", PcKey::PageDown),
    ("Up", PcKey::Up),
    ("Down", PcKey::Down),
    ("Left", PcKey::Left),
    ("Right", PcKey::Right),
    ("Plus", PcKey::Vk(0xBB)),
    ("Ctrl", PcKey::Ctrl),
    ("Shift", PcKey::Shift),
    ("Alt", PcKey::Alt),
];

/// Punctuation, as the keys are on a US keyboard.
const MARKS: [(char, u8); 11] = [
    ('=', 0xBB),
    ('-', 0xBD),
    (',', 0xBC),
    ('.', 0xBE),
    (';', 0xBA),
    ('/', 0xBF),
    ('`', 0xC0),
    ('[', 0xDB),
    ('\\', 0xDC),
    (']', 0xDD),
    ('\'', 0xDE),
];

/// Windows' number for F1; the others follow it.
const F1: u8 = 0x70;

/// Some keys held around one that is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    held: [bool; 4],
    key: PcKey,
}

impl Chord {
    /// Reads "Ctrl+Shift+T". `None` for anything that isn't understood.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut held = [false; 4];
        let mut parts = text.split('+').map(str::trim).peekable();
        loop {
            let part = parts.next()?;
            if parts.peek().is_none() {
                // The last one is pressed. The Windows key can be alone.
                let key = key_named(part)?;
                let twice = HELD.iter().zip(held).any(|((_, k), on)| on && *k == key);
                return (!twice).then_some(Self { held, key });
            }
            let place = HELD.iter().position(|(name, _)| name.eq_ignore_ascii_case(part))?;
            if std::mem::replace(held.get_mut(place)?, true) {
                return None;
            }
        }
    }

    /// The way it is written in the settings.
    #[must_use]
    pub fn name(&self) -> String {
        let held = HELD.iter().zip(self.held).filter(|(_, on)| *on).map(|((name, _), _)| *name);
        let mut names: Vec<String> = held.map(str::to_owned).collect();
        names.push(key_name(self.key));
        names.join("+")
    }

    /// Presses all of it, and lets all of it go at once.
    pub(crate) fn press(&self, out: &mut Vec<Action>) {
        let held: Vec<PcKey> =
            HELD.iter().zip(self.held).filter(|(_, on)| *on).map(|((_, k), _)| *k).collect();
        crate::moving::chord(&held, self.key, out);
    }
}

fn key_named(name: &str) -> Option<PcKey> {
    if name.eq_ignore_ascii_case("Win") {
        return Some(PcKey::Windows);
    }
    if let Some((_, key)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Some(*key);
    }
    let mut letters = name.chars();
    let first = letters.next()?;
    if letters.next().is_none() {
        if first.is_ascii_alphanumeric() {
            // Windows numbers these as their capital letters.
            return u8::try_from(first.to_ascii_uppercase()).ok().map(PcKey::Vk);
        }
        return MARKS.iter().find(|(mark, _)| *mark == first).map(|(_, code)| PcKey::Vk(*code));
    }
    let number: u8 = name.strip_prefix(['F', 'f'])?.parse().ok()?;
    (1..=12).contains(&number).then(|| PcKey::Vk(F1 + number - 1))
}

#[allow(clippy::wildcard_enum_match_arm)] // Every other key has its name above.
fn key_name(key: PcKey) -> String {
    if key == PcKey::Windows {
        return "Win".to_owned();
    }
    // Marks first, so that "=" is written as it was most likely typed.
    if let PcKey::Vk(code) = key
        && let Some((mark, _)) = MARKS.iter().find(|(_, c)| *c == code)
    {
        return mark.to_string();
    }
    if let Some((name, _)) = NAMED.iter().find(|(_, k)| *k == key) {
        return (*name).to_owned();
    }
    match key {
        PcKey::Vk(code @ F1..) => format!("F{}", code - F1 + 1),
        PcKey::Vk(code) => char::from(code).to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_read_back_as_they_were_written() {
        for text in
            ["Ctrl+Shift+T", "Alt+F4", "Win", "Win+Left", "Ctrl+=", "Ctrl+-", "F12", "9", "Ctrl+Space"]
        {
            assert_eq!(Chord::parse(text).map(|c| c.name()).as_deref(), Some(text));
        }
        assert_eq!(Chord::parse("ctrl + shift + t"), Chord::parse("Ctrl+Shift+T"));
        assert_eq!(Chord::parse("Ctrl+Plus"), Chord::parse("Ctrl+="));
    }

    #[test]
    fn nonsense_is_refused() {
        for text in
            ["", "+", "Ctrl+", "T+Ctrl", "Ctrl+Ctrl+A", "Ctrl+Ctrl", "F13", "F0", "é", "open x", "Ctrl T"]
        {
            assert_eq!(Chord::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn every_key_goes_down_and_up_again() {
        let mut out = Vec::new();
        Chord::parse("Ctrl+Alt+Delete").iter().for_each(|c| c.press(&mut out));
        let downs = out.iter().filter(|a| matches!(a, Action::Down(_))).count();
        assert_eq!((downs, out.len()), (3, 6));
    }
}
