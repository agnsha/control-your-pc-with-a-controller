//! One round of copying phrases in one way.

use super::{Effect, Run};
use brain::{Method, Output, Typist};
use model::tuning::{showing, trial as tune};
use model::{PadRecord, Vec2};
use recorder::Entry;
use screen::{ButtonNames, TypingPage};
use trial::{Attempt, Phrases, Tally};
use words::Guess;

/// A round in progress.
#[derive(Debug)]
pub(super) struct Round {
    way: Method,
    run: Run,
    seconds: u32,
    typist: Typist,
    phrases: Phrases,
    attempt: Attempt,
    warm_up_done: usize,
    tally: Tally,
}

impl Round {
    pub(super) fn new(
        way: Method,
        run: Run,
        seconds: u32,
        aim_speed: usize,
        seed: u64,
        effects: &mut Vec<Effect>,
    ) -> Self {
        let mut round = Self {
            way,
            run,
            seconds,
            typist: Typist::new(way, aim_speed),
            phrases: Phrases::mixed(seed),
            attempt: Attempt::new(""),
            warm_up_done: 0,
            tally: Tally::default(),
        };
        effects.push(Effect::Record(Entry::Note(format!("way={} aim-speed={aim_speed}", trial::code(way)))));
        round.go_on(effects);
        round
    }

    pub(super) const fn way(&self) -> Method {
        self.way
    }

    pub(super) const fn run(&self) -> &Run {
        &self.run
    }

    /// Drops what was half typed, because its time no longer means anything.
    pub(super) fn interrupt(&mut self) {
        self.typist.drop_input();
    }

    /// Deals a new phrase and clears the line.
    pub(super) fn go_on(&mut self, effects: &mut Vec<Effect>) {
        let (number, phrase) = self.phrases.deal();
        self.attempt = Attempt::new(phrase);
        effects.push(Effect::Record(Entry::Note(format!("phrase={number}"))));
        let out = self.typist.start_fresh();
        effects.extend(out.ask.map(Effect::Ask));
    }

    /// Takes in one reading. Returns the numbers when the round is over.
    pub(super) fn reading(
        &mut self,
        record: &PadRecord,
        moved: Vec2,
        effects: &mut Vec<Effect>,
    ) -> Option<Tally> {
        let out = self.typist.step(record, moved);
        self.take_in(out, record.time_us, effects)
    }

    pub(super) fn answer(&mut self, guess: Guess, now_us: u64, effects: &mut Vec<Effect>) {
        let out = self.typist.answer(guess);
        // A guess never presses Enter, so it can't end the round.
        self.take_in(out, now_us, effects);
    }

    fn take_in(&mut self, out: Output, now_us: u64, effects: &mut Vec<Effect>) -> Option<Tally> {
        if let Some(began_us) = out.swipe_began_us {
            self.attempt.hand_moved(began_us);
        }
        let entered = self.attempt.apply(&out.actions, now_us);
        effects.extend(out.ask.map(Effect::Ask));
        if !entered {
            return None;
        }
        if let Some(numbers) = self.attempt.finish() {
            if self.warm_up_done < tune::WARM_UP_PHRASES {
                self.warm_up_done += 1;
            } else {
                self.tally.add(&numbers);
            }
        }
        if self.tally.seconds >= f64::from(self.seconds) {
            return Some(self.tally);
        }
        self.go_on(effects);
        None
    }

    pub(super) fn page(&self, names: ButtonNames, now_us: u64) -> TypingPage {
        let warm_up = self.warm_up_done < tune::WARM_UP_PHRASES;
        let running = if warm_up { 0.0 } else { self.attempt.running(now_us) };
        let done = ((self.tally.seconds + running) / f64::from(self.seconds)) as f32;
        TypingPage {
            way: trial::name(self.way).into(),
            stage: if warm_up {
                format!("Warm-up {} of {}, not timed", self.warm_up_done + 1, tune::WARM_UP_PHRASES)
            } else {
                format!("Phrase {}", self.tally.phrases + 1)
            },
            progress: (done * showing::PROGRESS_STEPS).round() / showing::PROGRESS_STEPS,
            wanted: self.attempt.wanted().into(),
            typed: self.attempt.typed().into(),
            view: self.typist.view(),
            names,
            picks: self.way != Method::KeyByKey,
        }
    }
}
