//! Runs the test on threads of its own: one reads the controller and decides,
//! one guesses words. The window only draws the newest picture.

use crate::files::Files;
use crate::flow::{Effect, Flow, Input};
use model::PadEvent;
use model::tuning::showing;
use recorder::{Entry, Recorder};
use screen::{Message, Scene};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};
use support::{Guessing, Newest, Source};
use words::Guesser;

/// The window's side of the running test.
#[derive(Debug)]
pub struct Engine {
    pictures: Arc<Newest<Scene>>,
    inputs: Option<Sender<Input>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Engine {
    /// Starts reading the controller, or plays `replay` instead. `wake` is called whenever there is a new picture.
    ///
    /// # Errors
    /// If the word list is damaged or no thread can be started.
    pub fn start(
        flow: Flow,
        files: Files,
        replay: Option<Vec<Entry>>,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let guessing = Guessing::start(Guesser::english()?)?;
        let pictures = Arc::new(Newest::new());
        let (inputs, from_window) = channel();
        let show = Arc::clone(&pictures);
        let report = files.crash_report().display().to_string();
        let thread = thread::Builder::new().name("input".into()).spawn(move || {
            let mut session = Session { flow, files, guessing, recorder: None, replay };
            let ran = catch_unwind(AssertUnwindSafe(|| session.run(&from_window, &show, &wake)));
            if ran.is_err() {
                // Nothing of the session is used again after a crash.
                show.put(crashed_page(&report));
                wake();
            }
        })?;
        Ok(Self { pictures, inputs: Some(inputs), thread: Some(thread) })
    }

    /// The newest picture, if it was not taken yet.
    #[must_use]
    pub fn picture(&self) -> Option<Scene> {
        self.pictures.take()
    }

    /// Passes on a key or a click.
    pub fn send(&self, input: Input) {
        if let Some(inputs) = &self.inputs
            && inputs.send(input).is_err()
        {
            // The test has stopped, and its last picture says so.
        }
    }
}

impl Drop for Engine {
    /// Stops the threads and lets a recording finish.
    fn drop(&mut self) {
        self.inputs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            // The crash report has been written already.
        }
    }
}

struct Session {
    flow: Flow,
    files: Files,
    guessing: Guessing,
    recorder: Option<Recorder>,
    replay: Option<Vec<Entry>>,
}

impl Session {
    fn run(&mut self, from_window: &Receiver<Input>, show: &Newest<Scene>, wake: &dyn Fn()) {
        let mut source = Source::open(self.replay.take()).unwrap_or_else(|e| {
            self.flow.notify(e.to_string());
            Source::nothing()
        });
        let mut shown: Option<Scene> = None;
        let mut last_look = Instant::now();
        let mut events: Vec<PadEvent> = Vec::new();
        loop {
            source.wait(&mut events);
            let now_us = source.now_us();
            for event in events.drain(..) {
                self.take(Input::Pad(event), now_us);
            }
            let guesses: Vec<_> = self.guessing.answers().collect();
            for guess in guesses {
                self.take(Input::Guess(guess), now_us);
            }
            loop {
                match from_window.try_recv() {
                    Ok(input) => self.take(input, now_us),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.stop_recording();
                        return;
                    }
                }
            }
            // While the window has not taken the last picture, making another
            // would be wasted work.
            let due = last_look.elapsed() >= Duration::from_micros(showing::PICTURE_EVERY_US);
            if due && show.is_empty() {
                last_look = Instant::now();
                let scene = self.flow.scene(now_us);
                if shown.as_ref() != Some(&scene) {
                    show.put(scene.clone());
                    shown = Some(scene);
                    wake();
                }
            }
        }
    }

    fn take(&mut self, input: Input, now_us: u64) {
        for effect in self.flow.step(input, now_us) {
            self.carry_out(effect);
        }
    }

    fn carry_out(&mut self, effect: Effect) {
        match effect {
            Effect::Ask(request) => self.guessing.ask(request),
            Effect::Save(row) => {
                if let Err(e) = self.files.add_row(&row) {
                    self.flow.notify(format!("This round could not be saved: {e}"));
                }
            }
            Effect::KeepSettings(settings) => {
                if let Err(e) = self.files.keep_settings(settings) {
                    self.flow.notify(format!("Settings could not be saved: {e}"));
                }
            }
            Effect::StartRecording => match self.files.new_recording() {
                Ok(recorder) => self.recorder = Some(recorder),
                Err(e) => self.flow.notify(format!("Movements can't be saved: {e}")),
            },
            Effect::Record(entry) => self.record(entry),
            Effect::StopRecording => self.stop_recording(),
        }
    }

    fn record(&mut self, entry: Entry) {
        if let Some(recorder) = &self.recorder
            && let Err(why) = recorder.add(entry)
        {
            self.flow.notify(why.to_string());
            self.stop_recording();
        }
    }

    fn stop_recording(&mut self) {
        if let Some(recorder) = self.recorder.take()
            && let Err(e) = recorder.finish()
        {
            self.flow.notify(format!("The recording is incomplete: {e}"));
        }
    }
}

/// Shown when the input thread has crashed.
fn crashed_page(report: &str) -> Scene {
    Scene::Message(Message {
        title: "The test stopped working".into(),
        lines: vec![
            "Finished rounds are saved. Close this window and start the test again.".into(),
            format!("What went wrong is written in {report}"),
        ],
        ..Message::default()
    })
}
