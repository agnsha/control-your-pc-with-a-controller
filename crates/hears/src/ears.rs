//! The thread that listens and writes down, so that nothing else waits.

use crate::engine::Model;
use crate::mic::Recording;
use crate::text::{clean, loudness, trimmed};
use model::tuning::hearing as tune;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// How one round ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// What was said.
    Words(String),
    /// Silence, or nothing that is a word.
    Nothing,
    /// The microphone can't be opened.
    NoMicrophone,
    /// The model file can't be read.
    NoModel,
}

/// News from the thread, with the number of the round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Listening stopped by itself, after a minute.
    TimeUp(u32),
    /// The round is over.
    Done(u32, Outcome),
}

enum Command {
    Record(u32, Arc<AtomicBool>),
    Hint(String),
    Stop,
    Cancel,
}

/// Work for the thread that has the model.
enum Job {
    /// Read the model, while the person still talks.
    Ready,
    /// Write this down, unless it has been thrown away.
    Write(u32, Vec<f32>, Arc<AtomicBool>),
    /// Words that may be said.
    Hint(String),
}

/// The handle of two threads: one for the microphone, which answers at once,
/// and one for the model, which takes seconds. Both end when this is dropped.
pub struct Ears {
    commands: Sender<Command>,
    events: Receiver<Event>,
    /// True makes the engine give up on the last round.
    thrown: Arc<AtomicBool>,
}

impl Ears {
    /// Starts the threads. The model is read when it is first needed.
    ///
    /// # Errors
    /// If there is no thread.
    pub fn start(model: PathBuf) -> io::Result<Self> {
        let (commands, asked) = channel();
        let (tell, events) = channel();
        let (jobs, work) = channel();
        let done = tell.clone();
        std::thread::Builder::new().name("writes".into()).spawn(move || write(&model, &work, &done))?;
        std::thread::Builder::new().name("hears".into()).spawn(move || listen(&asked, &jobs, &tell))?;
        Ok(Self { commands, events, thrown: Arc::default() })
    }

    /// Throws away what is going on and listens.
    pub fn record(&mut self, number: u32) {
        self.cancel();
        self.thrown = Arc::default();
        self.send(Command::Record(number, Arc::clone(&self.thrown)));
    }

    /// Words such as names that are likely to be said.
    pub fn hint(&self, words: &str) {
        self.send(Command::Hint(words.to_owned()));
    }

    /// Stops listening and writes it down.
    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    /// Throws it away.
    pub fn cancel(&self) {
        self.thrown.store(true, Ordering::Relaxed);
        self.send(Command::Cancel);
    }

    /// What has happened since the last time.
    pub fn events(&self) -> impl Iterator<Item = Event> {
        self.events.try_iter()
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            // Only after a crash, which has its own report.
        }
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        self.thrown.store(true, Ordering::Relaxed);
    }
}

fn listen(asked: &Receiver<Command>, jobs: &Sender<Job>, tell: &Sender<Event>) {
    let mut recording: Option<(u32, Arc<AtomicBool>, Recording)> = None;
    loop {
        let command = if recording.is_some() {
            // Only the buttons stop it before the room for it is full.
            asked.recv_timeout(Duration::from_secs(tune::LONGEST_S))
        } else {
            asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        let full = match command {
            Ok(Command::Record(number, thrown)) => {
                recording = Recording::start(tune::LONGEST_S).map(|r| (number, thrown, r));
                let fine = if recording.is_some() {
                    jobs.send(Job::Ready).is_ok()
                } else {
                    tell.send(Event::Done(number, Outcome::NoMicrophone)).is_ok()
                };
                if !fine {
                    return;
                }
                continue;
            }
            Ok(Command::Stop) => false,
            Ok(Command::Hint(words)) => {
                if jobs.send(Job::Hint(words)).is_err() {
                    return;
                }
                continue;
            }
            Ok(Command::Cancel) => {
                recording = None;
                continue;
            }
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let Some((number, thrown, heard)) = recording.take() else { continue };
        if full && tell.send(Event::TimeUp(number)).is_err() {
            return;
        }
        if jobs.send(Job::Write(number, heard.end(), thrown)).is_err() {
            return;
        }
    }
}

fn write(file: &Path, work: &Receiver<Job>, tell: &Sender<Event>) {
    let mut model: Option<Model> = None;
    let mut hint = String::new();
    loop {
        match work.recv_timeout(Duration::from_secs(tune::KEEP_MODEL_S)) {
            // A file that can't be read is told about when they stop.
            Ok(Job::Ready) => model = model.or_else(|| Model::load(file)),
            Ok(Job::Hint(words)) => hint = words,
            Ok(Job::Write(number, samples, thrown)) => {
                if thrown.load(Ordering::Relaxed) {
                    continue;
                }
                let loud = loudness(&samples);
                let outcome = if loud < tune::QUIET {
                    Outcome::Nothing
                } else {
                    model = model.or_else(|| Model::load(file));
                    match &mut model {
                        None => Outcome::NoModel,
                        Some(model) => model
                            .write_down(trimmed(&samples), &hint, &thrown)
                            .and_then(|heard| clean(&heard, loud < tune::FAINT))
                            .map_or(Outcome::Nothing, Outcome::Words),
                    }
                };
                if tell.send(Event::Done(number, outcome)).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => model = None,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
