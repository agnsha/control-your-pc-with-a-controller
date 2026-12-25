//! Everything that can go wrong, what the app says then, and the way back.
//!
//! `docs/errors.md` is the same list for people, with what the app does by
//! itself. A test keeps the two the same.

use screen::{Notice, WayOut};

/// The code of [`Trouble::Steam`], which is told only until it is put away.
pub const STEAM: &str = "steam";

/// Something that stays wrong until somebody does something about it. It is
/// shown in the window, and as a short sign when it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The part that reads controllers did not start.
    NoReader,
    /// Another program uses the controller too.
    Meddler(&'static str, &'static str),
    /// Steam runs. It takes controllers only when somebody has set it up so.
    Steam,
    /// Windows does not tell what is on the screen.
    NoTargets,
    /// A line in the settings file.
    SettingsLine,
    /// The settings file is no text.
    SettingsUnreadable,
    /// The settings file can't be written.
    SettingsNotSaved,
    /// The file with what was learned was damaged.
    LearnedDamaged,
    /// The same file can't be written.
    LearnedNotSaved,
    /// The app crashed and was started again.
    Crashed,
    /// Windows refused to start the app by itself.
    AutoStart,
    /// The keys for switching off are in use.
    OffKeys,
    /// This Windows has no voice typing.
    SpeechTooOld,
    /// There is no microphone.
    SpeechMicrophone,
    /// Programs may not use the microphone.
    SpeechPermission,
    /// Speech recognition is switched off.
    SpeechOnline,
}

impl Trouble {
    /// The worst first.
    pub const ALL: [Self; 16] = [
        Self::NoReader,
        Self::Meddler("DS4Windows is running", "Please close it, or the controller works twice."),
        Self::NoTargets,
        Self::SettingsUnreadable,
        Self::SettingsLine,
        Self::SettingsNotSaved,
        Self::LearnedDamaged,
        Self::LearnedNotSaved,
        Self::Crashed,
        Self::AutoStart,
        Self::OffKeys,
        Self::Steam,
        Self::SpeechTooOld,
        Self::SpeechMicrophone,
        Self::SpeechPermission,
        Self::SpeechOnline,
    ];

    /// What the window shows.
    #[must_use]
    pub const fn notice(self) -> Notice {
        let (code, title, says, way_out) = match self {
            Self::NoReader => (
                "no reader",
                "Controllers can't be read",
                "Something in Windows is in the way. Start the app again, or else the PC.",
                Some(("Start again", WayOut::Again)),
            ),
            Self::Meddler(title, says) => ("meddler", title, says, None),
            Self::Steam => (
                STEAM,
                "Steam is running",
                "If the pointer moves twice, quit Steam or switch off Steam Input.",
                None,
            ),
            Self::NoTargets => (
                "no targets",
                "Jumping doesn't work right now",
                "Steering, clicking and scrolling still work. Only the jumps are gone.",
                Some(("Start again", WayOut::Again)),
            ),
            Self::SettingsLine => (
                "settings line",
                "A line in the settings file makes no sense",
                "Its last good value counts, and so do all other lines.",
                Some(("Open the file", WayOut::File)),
            ),
            Self::SettingsUnreadable => (
                "settings unreadable",
                "The settings file can't be read",
                "The settings from before count.",
                Some(("Write a new one", WayOut::UsualSettings)),
            ),
            Self::SettingsNotSaved => (
                "settings not saved",
                "Your settings can't be saved",
                "They count until the app closes. Is the disk full, or the folder locked?",
                Some(("Open the folder", WayOut::Folder)),
            ),
            Self::LearnedDamaged => (
                "learned damaged",
                "The file with what it learned was damaged",
                "The app learns your aim again. The damaged file is kept beside the new one.",
                Some(("Open the folder", WayOut::Folder)),
            ),
            Self::LearnedNotSaved => (
                "learned not saved",
                "What it learns can't be saved",
                "It counts until the app closes. Is the disk full, or the folder locked?",
                Some(("Open the folder", WayOut::Folder)),
            ),
            Self::Crashed => (
                "crashed",
                "The app had a problem and started again",
                "No key was left down. What happened is in crash.txt.",
                Some(("Open the folder", WayOut::Folder)),
            ),
            Self::AutoStart => (
                "auto start",
                "Windows didn't let the app start by itself",
                "On a PC from work or school, somebody else may decide that.",
                None,
            ),
            Self::OffKeys => (
                "off keys",
                "Ctrl, Alt, Shift and P belong to another program",
                "To switch the controller off, hold its two small buttons for a second.",
                None,
            ),
            Self::SpeechTooOld => (
                "speech too old",
                "This Windows is too old for voice typing",
                "It needs Windows 10 or 11.",
                None,
            ),
            Self::SpeechMicrophone => (
                "speech microphone",
                "No microphone found",
                "Connect one, and speaking works at once.",
                Some(("Open its settings", WayOut::Microphone)),
            ),
            Self::SpeechPermission => (
                "speech permission",
                "Windows blocks the microphone",
                "Allow programs to use it in the privacy settings.",
                Some(("Open its settings", WayOut::Microphone)),
            ),
            Self::SpeechOnline => (
                "speech online",
                "Speech recognition is off in Windows",
                "Switch on online speech recognition, and speaking works.",
                Some(("Open its settings", WayOut::Speech)),
            ),
        };
        Notice { code, title, says, way_out }
    }

    /// All of it in one line, for where there is no window.
    #[must_use]
    pub fn in_words(self) -> String {
        let Notice { title, says, .. } = self.notice();
        format!("{title}. {says}")
    }

    /// Speaking says it itself when somebody tries to.
    const fn is_about_speaking(self) -> bool {
        matches!(
            self,
            Self::SpeechTooOld | Self::SpeechMicrophone | Self::SpeechPermission | Self::SpeechOnline
        )
    }

    /// Does the person have to know it even when the window is closed?
    #[must_use]
    pub const fn is_urgent(self) -> bool {
        !self.is_about_speaking() && !matches!(self, Self::Steam)
    }
}

/// What is wrong now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Troubles(Vec<Trouble>);

impl Troubles {
    /// Something is wrong, or no longer. True when that is news.
    pub fn set(&mut self, trouble: Trouble, is: bool) -> bool {
        let same = |t: &Trouble| t.notice().code == trouble.notice().code;
        let was = self.0.iter().any(same);
        self.0.retain(|t| !same(t));
        if is {
            self.0.push(trouble);
            let place = |t: &Trouble| Trouble::ALL.iter().position(|a| a.notice().code == t.notice().code);
            self.0.sort_by_key(place);
        }
        was != is
    }

    /// For the foot of the window, the worst first. What is wrong with
    /// speaking stands beside its own line in the settings, because many a PC
    /// has no microphone and is fine without.
    #[must_use]
    pub fn notices(&self) -> Vec<Notice> {
        self.0.iter().filter(|t| !t.is_about_speaking()).map(|t| t.notice()).collect()
    }
}

/// Lines that float for a moment and need nothing but to be known.
pub mod signs {
    /// The controller was unplugged, ran empty or went too far away.
    pub const GONE: &str = "The controller is gone. Nothing is held down.";
    /// Readings come in with holes.
    pub const WEAK: &str = "The controller's signal is weak. Move closer, or use a cable.";
    /// Windows keeps the app out of this window.
    pub const OUT_OF_REACH: &str =
        "This window runs as administrator, so Windows blocks the controller there.";
    /// It was not still while it was measured.
    pub const MOVED: &str = "It moved, so nothing was changed. Please try again.";
    /// A game is in front.
    pub const GAME: &str = "A game is in front, so the controller is left to it.";
    /// Windows does not stop.
    pub const STILL_LISTENS: &str =
        "Windows is still listening. Say \"stop listening\", or click its microphone.";
    /// "Scratch that" with nothing of the app's own left to take back.
    pub const NOTHING_TO_SCRATCH: &str = "There is nothing of mine to take back here.";
    /// A command was asked for and only Windows listens.
    pub const NO_COMMANDS: &str =
        "Commands need speaking on this PC. Choose it under Settings, Speak to type.";
    /// All of them, to compare them with the list for people.
    #[cfg(test)]
    pub const ALL: [&str; 8] =
        [GONE, WEAK, OUT_OF_REACH, MOVED, GAME, STILL_LISTENS, NOTHING_TO_SCRATCH, NO_COMMANDS];
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_trouble_says_what_is_wrong_and_what_happens_now() {
        let mut codes = BTreeSet::new();
        for trouble in Trouble::ALL {
            let notice = trouble.notice();
            assert!(codes.insert(notice.code), "{} is there twice", notice.code);
            assert!(!notice.title.ends_with('.') && notice.title.len() < 52, "{}", notice.title);
            // Beside a button there is less room.
            let room = if notice.way_out.is_some() { 80 } else { 95 };
            assert!(notice.says.ends_with(['.', '?']) && notice.says.len() < room, "{}", notice.says);
            for word in ["error", "failed", "invalid", "exception", "null"] {
                let text = format!("{} {}", notice.title, notice.says).to_lowercase();
                assert!(!text.contains(word), "{text}: that is no word for people");
            }
        }
    }

    #[test]
    fn the_list_for_people_is_the_same() {
        let list = include_str!("../../../docs/errors.md");
        for trouble in Trouble::ALL.into_iter().filter(|t| !matches!(t, Trouble::Meddler(..))) {
            let notice = trouble.notice();
            assert!(list.contains(notice.title), "{} is missing", notice.title);
            if let Some((says, _)) = notice.way_out {
                assert!(list.contains(says), "{says} is missing");
            }
        }
        for sign in signs::ALL {
            assert!(list.contains(sign), "{sign} is missing");
        }
    }

    #[test]
    fn the_worst_comes_first_and_each_only_once() {
        let mut now = Troubles::default();
        assert!(now.set(Trouble::OffKeys, true));
        assert!(now.set(Trouble::Meddler("DS4Windows is running", "Close it."), true));
        assert!(
            !now.set(Trouble::Meddler("reWASD is running", "Close it."), true),
            "the same kind is no news"
        );
        assert!(now.set(Trouble::NoReader, true));
        let titles: Vec<&str> = now.notices().iter().map(|n| n.title).collect();
        assert_eq!(titles[1], "reWASD is running");
        assert_eq!((titles.len(), titles[0]), (3, Trouble::NoReader.notice().title));
        assert!(now.set(Trouble::NoReader, false));
        assert!(!now.set(Trouble::NoReader, false));
        assert_eq!(now.notices().len(), 2);
    }
}
