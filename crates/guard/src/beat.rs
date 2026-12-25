//! The app's side: signs of life.

use model::PcKey;
use model::tuning::guarding as tune;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::thread;

/// Tells the guard which keys are down.
///
/// Writing happens on a thread of its own, so a guard that hangs can never
/// make the controller lag.
#[derive(Debug)]
pub struct Heart {
    lines: SyncSender<String>,
    said: Option<(u64, BTreeSet<PcKey>)>,
}

impl Heart {
    /// Starts talking to the guard.
    ///
    /// # Errors
    /// If Windows gives no thread.
    pub fn start(mut to_guard: impl Write + Send + 'static) -> io::Result<Self> {
        let (lines, from_app) = sync_channel::<String>(4);
        thread::Builder::new().name("heart".into()).spawn(move || {
            for line in from_app {
                if to_guard.write_all(line.as_bytes()).and_then(|()| to_guard.flush()).is_err() {
                    return;
                }
            }
        })?;
        Ok(Self { lines, said: None })
    }

    /// Call this with every reading. It speaks when it is time to, or when
    /// something changed. False means that the guard is gone.
    pub fn beat(&mut self, held: &BTreeSet<PcKey>, now_us: u64) -> bool {
        if let Some((when, what)) = &self.said
            && what == held
            && now_us.saturating_sub(*when) < tune::BEAT_MS * 1_000
        {
            return true;
        }
        match self.lines.try_send(to_line(held)) {
            Ok(()) => {
                self.said = Some((now_us, held.clone()));
                true
            }
            // Said again with the next reading.
            Err(TrySendError::Full(_)) => true,
            Err(TrySendError::Disconnected(_)) => false,
        }
    }
}

fn to_line(held: &BTreeSet<PcKey>) -> String {
    let mut line = String::from("holding");
    for key in held {
        if write!(line, " {}", *key as u8).is_err() {
            // Writing into memory does not fail.
        }
    }
    line.push('\n');
    line
}

/// The line with which an app says why it can't go on. The guard shows it,
/// because an app that shows a message itself looks as if it hangs.
#[must_use]
pub fn farewell(problem: &str) -> String {
    format!("problem {}\n", problem.replace(['\r', '\n'], " "))
}

pub(crate) fn problem_in(line: &str) -> Option<&str> {
    line.strip_prefix("problem ")
}

/// Reads a line back. `None` for anything else the app may have printed.
pub(crate) fn from_line(line: &str) -> Option<BTreeSet<PcKey>> {
    line.trim_end()
        .strip_prefix("holding")?
        .split_whitespace()
        .map(|n| n.parse::<usize>().ok().and_then(|n| PcKey::ALL.get(n).copied()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Paper(Arc<Mutex<Vec<u8>>>);

    impl Write for Paper {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn held_keys_read_back_as_they_were_said() {
        for held in [BTreeSet::new(), BTreeSet::from([PcKey::MouseLeft]), PcKey::ALL.into_iter().collect()] {
            assert_eq!(from_line(&to_line(&held)), Some(held));
        }
        assert_eq!(from_line("something else"), None);
        assert_eq!(from_line("holding 99"), None);
    }

    #[test]
    fn it_speaks_at_a_change_and_every_now_and_then() {
        let paper = Paper::default();
        let mut heart = Heart::start(paper.clone()).unwrap();
        let (held, nothing) = (BTreeSet::from([PcKey::Alt]), BTreeSet::new());
        for ms in 0..=450 {
            assert!(heart.beat(if ms < 250 { &held } else { &nothing }, ms * 1_000));
            // Slow enough for the writing thread to keep up.
            if ms % 50 == 0 {
                thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        drop(heart);
        thread::sleep(std::time::Duration::from_millis(50));
        let said = String::from_utf8(paper.0.lock().unwrap().clone()).unwrap();
        assert_eq!(said, "holding 8\nholding 8\nholding\nholding\n");
    }

    #[test]
    fn a_guard_that_hangs_never_blocks_the_app() {
        struct Stuck;
        impl Write for Stuck {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                loop {
                    thread::park();
                }
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut heart = Heart::start(Stuck).unwrap();
        for i in 0..100 {
            assert!(heart.beat(&BTreeSet::new(), i * 1_000_000));
        }
    }
}
