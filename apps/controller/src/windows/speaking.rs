//! What to tell the person while Windows types what they say.

use desktop::{Hears, Listening, Missing, who_listens};
use screen::Mood;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use support::Newest;

/// When it does not stop.
pub const STILL_LISTENS: &str =
    "Windows is still listening. Say \"stop listening\", or click its microphone.";

/// How often to ask Windows.
pub const ASK_EVERY: Duration = Duration::from_millis(250);

/// Looks for what speaking needs, on a thread of its own. Asking for the
/// microphones can take seconds when Windows' sound is still starting.
#[derive(Debug)]
pub struct Checker {
    ask: Sender<()>,
    answer: Arc<Newest<Option<Missing>>>,
}

impl Checker {
    /// Starts it and asks once.
    ///
    /// # Errors
    /// If the thread can't be started.
    pub fn start() -> io::Result<Self> {
        let (ask, asked) = channel();
        let answer = Arc::new(Newest::new());
        std::thread::Builder::new().name("speech".into()).spawn({
            let answer = Arc::clone(&answer);
            move || {
                while asked.recv().is_ok() {
                    // Several questions need only one answer.
                    while asked.try_recv().is_ok() {}
                    answer.put(desktop::speech_misses());
                }
            }
        })?;
        let checker = Self { ask, answer };
        checker.ask();
        Ok(checker)
    }

    /// Looks again.
    pub fn ask(&self) {
        if self.ask.send(()).is_err() {
            // Then the last answer stays.
        }
    }

    /// The answer, when there is a new one.
    pub fn answer(&self) -> Option<Option<Missing>> {
        self.answer.take()
    }
}

/// One round of speaking, from the button to the end.
#[derive(Debug, Default)]
pub struct Speaking {
    round: Option<Listening>,
    asked: Option<Instant>,
    last: Option<Hears>,
    ending: bool,
}

impl Speaking {
    /// The person wants to be heard, or no longer.
    pub fn want(&mut self, listen: bool, before: Option<Vec<String>>) {
        let ending =
            self.round.take().filter(|_| !listen && matches!(self.last, Some(Hears::Yes | Hears::Still)));
        *self = Self::default();
        if listen {
            self.round = Some(Listening::begin(before, Instant::now()));
        } else if let Some(mut round) = ending {
            // Windows has to be believed only when it has really stopped.
            round.end(Instant::now());
            self.round = Some(round);
            self.ending = true;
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
            Hears::Yes | Hears::Still => Some(true),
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
            (Some(Hears::Still), _) => {
                return (STILL_LISTENS.to_owned(), Mood::Warning);
            }
            (Some(Hears::NotYet) | None, _) if self.ending => "Stopping.".to_owned(),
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
