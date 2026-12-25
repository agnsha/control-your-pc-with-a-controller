//! Hands targets from the looking thread to the input thread.

use model::tuning::looking as tune;
use model::{Area, Target};
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

/// Looks at one screen and says what is there to point at.
pub trait Look {
    /// Takes a look. Called on the looking thread only.
    fn look(&mut self, screen: Area) -> Vec<Target>;
}

#[derive(Debug, Default)]
struct Inside {
    targets: Arc<[Target]>,
    /// Goes up whenever older looks stop being true.
    age: u64,
    wanted: Option<Area>,
    closed: bool,
}

/// What was seen last.
#[derive(Debug, Default)]
pub struct Board {
    inside: Mutex<Inside>,
    asked: Condvar,
}

impl Board {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The targets, or nothing while the screen has moved on.
    #[must_use]
    pub fn targets(&self) -> Arc<[Target]> {
        Arc::clone(&self.lock().targets)
    }

    /// The page moved or another window came: what is known is wrong now,
    /// and so will be the look that is still running.
    pub fn wipe(&self) {
        let mut inside = self.lock();
        inside.age += 1;
        if !inside.targets.is_empty() {
            inside.targets = Arc::default();
        }
    }

    /// Asks for a look at this screen.
    pub fn ask(&self, screen: Area) {
        self.lock().wanted = Some(screen);
        self.asked.notify_one();
    }

    /// Waits for the next question. `None` means the end.
    fn next(&self) -> Option<(Area, u64)> {
        let mut inside = self.lock();
        loop {
            if inside.closed {
                return None;
            }
            if let Some(screen) = inside.wanted.take() {
                return Some((screen, inside.age));
            }
            inside = self.asked.wait(inside).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn pin_up(&self, targets: Vec<Target>, age: u64) {
        let mut inside = self.lock();
        if inside.age == age {
            inside.targets = targets.into();
        }
    }
}

/// The looking thread.
#[derive(Debug)]
pub struct Finder {
    board: Arc<Board>,
}

impl Finder {
    /// Starts the thread. `start` makes the [`Look`] there, because the link
    /// to Windows has to stay on the thread that made it. When it can't be
    /// made, there are simply never any targets.
    ///
    /// # Errors
    /// If Windows gives no thread.
    pub fn start<L: Look>(start: impl FnOnce() -> Option<L> + Send + 'static) -> io::Result<Self> {
        let board = Arc::new(Board::default());
        let shared = Arc::clone(&board);
        thread::Builder::new().name("finder".into()).spawn(move || {
            let Some(mut eyes) = start() else { return };
            while let Some((screen, age)) = shared.next() {
                let began = Instant::now();
                let targets = eyes.look(screen);
                shared.pin_up(targets, age);
                thread::sleep(began.elapsed() * tune::PAUSE_SHARE);
            }
        })?;
        Ok(Self { board })
    }

    /// Where the results appear.
    #[must_use]
    pub const fn board(&self) -> &Arc<Board> {
        &self.board
    }
}

impl Drop for Finder {
    /// Tells the thread to end. It is not waited for, because a program that
    /// it is asking may not be answering.
    fn drop(&mut self) {
        self.board.lock().closed = true;
        self.board.asked.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::TargetKind;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    const SCREEN: Area = Area::new(0.0, 0.0, 100.0, 100.0);

    /// Sees one thing, but only when the test lets it.
    struct Slow(Receiver<()>);

    impl Look for Slow {
        fn look(&mut self, screen: Area) -> Vec<Target> {
            self.0.recv().unwrap();
            vec![Target { area: screen, kind: TargetKind::Click }]
        }
    }

    fn wait_until(what: impl Fn() -> bool) -> bool {
        (0..200).any(|_| {
            thread::sleep(Duration::from_millis(5));
            what()
        })
    }

    #[test]
    fn a_look_that_was_overtaken_is_thrown_away() {
        let (go, gate) = channel();
        let finder = Finder::start(move || Some(Slow(gate))).unwrap();
        let board = finder.board();
        board.ask(SCREEN);
        thread::sleep(Duration::from_millis(30));
        board.wipe();
        go.send(()).unwrap();
        thread::sleep(Duration::from_millis(50));
        assert!(board.targets().is_empty(), "the page has scrolled since");
        board.ask(SCREEN);
        go.send(()).unwrap();
        assert!(wait_until(|| board.targets().len() == 1));
        board.wipe();
        assert!(board.targets().is_empty());
    }

    #[test]
    fn a_pc_that_describes_nothing_gives_no_targets() {
        let finder = Finder::start(|| None::<Slow>).unwrap();
        finder.board().ask(SCREEN);
        thread::sleep(Duration::from_millis(20));
        assert!(finder.board().targets().is_empty());
    }
}
