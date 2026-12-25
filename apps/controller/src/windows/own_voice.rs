//! Speaking with the app's own engine, which runs on this PC: the rounds, the
//! words, and the download of the model it needs.

use crate::session::Told;
use brain::News;
use hears::{Download, Ears, Event, Outcome, Phase, Progress, Round, Step, model_file};
use screen::{Mood, VoiceModel};
use std::path::PathBuf;

const NOT_TYPED: &str = "Not typed, because another window came to the front. Say it again there.";
const NOTHING: &str = "Nothing was heard.";
const NO_MICROPHONE: &str = "The microphone can't be opened. Check Windows' settings for it.";
const NO_MODEL: &str = "The voice model can't be read. Download it again in the app's window.";

/// The engine is built for processors with AVX2 and stops the app on others.
fn fast() -> bool {
    std::arch::is_x86_feature_detected!("avx2")
}

/// The app's own voice typing.
pub struct OwnVoice {
    /// Where the model belongs. `None` when Windows names no folder for it.
    file: Option<PathBuf>,
    there: bool,
    /// Started when somebody first speaks.
    ears: Option<Ears>,
    round: Round,
    download: Option<Download>,
    percent: u8,
    /// Why the last download did not work.
    failed: Option<&'static str>,
}

impl OwnVoice {
    pub fn new() -> Self {
        let (file, there) = model_file().map_or((None, false), |(file, there)| (Some(file), there && fast()));
        let round = Round::default();
        Self { file, there, ears: None, round, download: None, percent: 0, failed: None }
    }

    /// The model is on this PC.
    pub const fn is_there(&self) -> bool {
        self.there
    }

    pub const fn model(&self) -> VoiceModel {
        match (&self.download, self.there) {
            (Some(_), _) => VoiceModel::Arriving(self.percent),
            (None, true) => VoiceModel::There,
            (None, false) => VoiceModel::Missing,
        }
    }

    /// Is there anything to wait for?
    pub fn is_busy(&self) -> bool {
        self.download.is_some() || self.round.phase() != Phase::Idle
    }

    /// What to say about the model, when that matters more than the rest.
    pub fn about_model(&self) -> Option<String> {
        match (self.model(), self.failed) {
            (VoiceModel::Arriving(percent), _) => {
                Some(format!("Downloading the voice model: {percent} percent."))
            }
            (VoiceModel::Missing, Some(why)) => Some(format!("{why} Nothing was kept.")),
            (VoiceModel::Missing | VoiceModel::There, _) => None,
        }
    }

    pub fn download(&mut self) {
        let Some(file) = self.file.clone().filter(|_| self.download.is_none()) else { return };
        if !fast() {
            self.failed = Some("This PC's processor is too old for it.");
            return;
        }
        (self.percent, self.there) = (0, false);
        self.download = Download::start(file).ok();
        self.failed = self.download.is_none().then_some("The download could not be started.");
    }

    pub fn stop_download(&mut self) {
        self.download = None;
    }

    /// `Some(true)` when the person wants to be heard, `Some(false)` when
    /// they are done speaking, `None` when speaking is closed.
    pub fn follow(&mut self, wants: Option<bool>, window: usize) {
        let Some(step) = self.round.follow(wants, window) else { return };
        if self.ears.is_none() {
            self.ears = self.file.clone().and_then(|file| Ears::start(file).ok());
        }
        let Some(ears) = &mut self.ears else { return };
        match step {
            Step::Record(number) => ears.record(number),
            Step::Stop => ears.stop(),
            Step::Cancel => ears.cancel(),
        }
    }

    /// What the session has to know, and whether the model has just arrived.
    /// `window` is the one in front now.
    pub fn look(&mut self, window: usize) -> (Vec<Told>, bool) {
        let mut tell = Vec::new();
        let not_listening = || Told::News(News::Listening(false));
        let events: Vec<Event> = self.ears.iter().flat_map(Ears::events).collect();
        for event in events {
            match event {
                Event::TimeUp(number) => {
                    if self.round.stopped(number) {
                        tell.push(not_listening());
                    }
                }
                Event::Done(number, outcome) => {
                    let Some(same) = self.round.answered(number, window) else { continue };
                    tell.push(not_listening());
                    let says = match outcome {
                        Outcome::Words(words) if same => {
                            // A space, so that the next sentence does not
                            // stick to this one.
                            tell.push(Told::Dictated(format!("{words} ")));
                            continue;
                        }
                        Outcome::Words(_) => NOT_TYPED,
                        Outcome::Nothing => NOTHING,
                        Outcome::NoMicrophone => NO_MICROPHONE,
                        Outcome::NoModel => {
                            self.there = false;
                            NO_MODEL
                        }
                    };
                    tell.push(Told::Say(says.into(), Mood::Warning));
                }
            }
        }
        // Speaking must not close by itself while it is being written down.
        if self.round.phase() == Phase::Writing {
            tell.push(Told::News(News::StillWriting));
        }
        let arrived = match self.download.as_mut().map(Download::progress) {
            Some(Progress::Running(percent)) => {
                self.percent = percent;
                false
            }
            Some(Progress::Done) => {
                (self.download, self.there) = (None, true);
                true
            }
            Some(Progress::Failed(why)) => {
                (self.download, self.failed) = (None, Some(why));
                false
            }
            None => false,
        };
        (tell, arrived)
    }

    /// The line at the foot of the screen. `button` starts and stops it.
    pub fn says(&self, button: &str) -> (String, Mood) {
        match self.round.phase() {
            Phase::Listening => ("Listening. Say what you want to type.".to_owned(), Mood::Typing),
            Phase::Writing => ("Writing it down.".to_owned(), Mood::Quick),
            Phase::Idle => (format!("Not listening. {button} starts it."), Mood::Quick),
        }
    }
}
