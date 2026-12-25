//! The input thread: reads the controller, decides and sends, over and over.

use crate::session::{Session, Show, Told, Wish};
use guard::Heart;
use model::PadEvent;
use model::tuning::showing;
use screen::Mood;
use sender::Outlet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use support::{Guessing, Log, Newest, Source};

/// What the thread needs besides the session.
pub struct Around<'a> {
    /// Settings and news from the desktop thread. It ends when this does.
    pub told: Receiver<Told>,
    /// The word guesser.
    pub guessing: Guessing,
    /// Signs of life for the guard.
    pub heart: Option<Heart>,
    /// Where the desktop thread picks up what to show.
    pub show: &'a Newest<Show>,
    /// Tells it that there is something.
    pub wake: &'a dyn Fn(),
    /// Notes for later.
    pub log: Option<Log>,
}

/// Runs until the desktop thread hangs up.
pub fn run<O: Outlet>(mut session: Session<O>, mut source: Source, mut around: Around<'_>) {
    let mut events: Vec<PadEvent> = Vec::new();
    let mut shown: Option<Show> = None;
    let mut last_look = Instant::now();
    loop {
        source.wait(&mut events);
        let now_us = source.now_us();
        for event in events.drain(..) {
            let when_us = if let PadEvent::Record(record) = &event { record.time_us } else { now_us };
            let wishes = session.take(Told::Pad(event), when_us);
            around.grant(wishes, &source);
        }
        let guesses: Vec<_> = around.guessing.answers().collect();
        for guess in guesses {
            let wishes = session.take(Told::Guess(guess), now_us);
            around.grant(wishes, &source);
        }
        loop {
            match around.told.try_recv() {
                Ok(told) => {
                    let wishes = session.take(told, now_us);
                    around.grant(wishes, &source);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        session.look_around(now_us);
        if around.heart.as_mut().is_some_and(|heart| !heart.beat(session.held(), now_us)) {
            // Somebody has ended the guard. Without it a crash could leave
            // keys stuck, so say it, and go on.
            around.heart = None;
            session.take(
                Told::Say("The safety watch has stopped. Please start the app again.".into(), Mood::Warning),
                now_us,
            );
        }
        // Showing comes last, and never while the last picture waits.
        let due = last_look.elapsed() >= Duration::from_micros(showing::PICTURE_EVERY_US);
        if due && around.show.is_empty() {
            last_look = Instant::now();
            let now = session.show(now_us);
            if shown.as_ref() != Some(&now) {
                around.show.put(now.clone());
                shown = Some(now);
                (around.wake)();
            }
        }
    }
}

impl Around<'_> {
    fn grant(&self, wishes: Vec<Wish>, source: &Source) {
        for wish in wishes {
            match wish {
                Wish::Ask(request) => self.guessing.ask(request),
                Wish::Feel(pad, feel) => source.feel(pad, feel),
                Wish::Log(line) => {
                    if let Some(log) = &self.log {
                        log.add(&line);
                    }
                }
            }
        }
    }
}
