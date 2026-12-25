//! What to tell the person while Windows types what they say.

use desktop::{Hears, Listening, Missing, who_listens};
use screen::Mood;
use std::time::{Duration, Instant};

/// How often to ask Windows.
pub const ASK_EVERY: Duration = Duration::from_millis(250);

/// One round of speaking, from the button to the end.
#[derive(Debug, Default)]
pub struct Speaking {
    round: Option<Listening>,
    asked: Option<Instant>,
    last: Option<Hears>,
}

impl Speaking {
    /// The person wants to be heard, or no longer.
    pub fn want(&mut self, listen: bool, before: Option<Vec<String>>) {
        *self = Self::default();
        if listen {
            self.round = Some(Listening::begin(before, Instant::now()));
        }
    }

    /// Is there anything to find out?
    pub const fn is_running(&self) -> bool {
        self.round.is_some()
    }

    /// Asks Windows now and then. Returns whether it listens, when that is
    /// news.
    pub fn look(&mut self) -> Option<bool> {
        let now = Instant::now();
        if self.asked.is_some_and(|t| now.duration_since(t) < ASK_EVERY) {
            return None;
        }
        self.asked = Some(now);
        let hears = self.round.as_mut()?.look(who_listens().as_deref(), now);
        if self.last.replace(hears) == Some(hears) {
            return None;
        }
        match hears {
            Hears::Yes => Some(true),
            Hears::Never | Hears::NoLonger => {
                self.round = None;
                Some(false)
            }
            Hears::NotYet | Hears::Unknown => None,
        }
    }

    /// The line to show. `button` starts and stops it.
    pub fn says(&self, missing: Option<Missing>, button: &str) -> (String, Mood) {
        let text = match (self.last, missing) {
            (Some(Hears::Yes), _) => "Listening. Say what you want to type.".to_owned(),
            (Some(Hears::Never), Some(missing)) => return (explain(missing).to_owned(), Mood::Warning),
            (Some(Hears::Never), None) => {
                let text = format!("Windows isn't listening. Click into a text box, then press {button}.");
                return (text, Mood::Warning);
            }
            (Some(Hears::NoLonger), _) => format!("Stopped listening. {button} starts it again."),
            (Some(Hears::Unknown), _) => "Speak when Windows shows its microphone.".to_owned(),
            (Some(Hears::NotYet) | None, _) if self.round.is_some() => "Starting voice typing.".to_owned(),
            (Some(Hears::NotYet) | None, _) => format!("Not listening. {button} starts it."),
        };
        let mood = if self.last == Some(Hears::Yes) { Mood::Typing } else { Mood::Quick };
        (text, mood)
    }
}

/// What is missing, and what to do about it.
pub const fn explain(missing: Missing) -> &'static str {
    match missing {
        Missing::NewerWindows => "This Windows is too old for voice typing. It needs Windows 10 or 11.",
        Missing::Microphone => "No microphone found. Connect one, then try again.",
        Missing::Permission => "Windows blocks the microphone. Allow it in its privacy settings.",
        Missing::OnlineSpeech => "Online speech recognition is off. Switch it on in Windows settings.",
    }
}
