//! The guard's side: listening, letting go, and deciding what comes next.

use crate::beat::{from_line, problem_in};
use model::PcKey;
use model::tuning::guarding as tune;
use std::collections::BTreeSet;
use std::io::{self, BufRead, BufReader, Read};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

/// Why listening ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The app is gone.
    Gone,
    /// The app is there but has said nothing for very long.
    Hangs,
}

/// What came of listening.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// Why it ended.
    pub ending: Ending,
    /// The app's own word on why it could not go on.
    pub problem: Option<String>,
}

/// Listens to the app until it is gone or hangs. `let_go` is called with the
/// keys that were left down.
///
/// # Errors
/// If Windows gives no thread.
pub fn watch(
    from_app: impl Read + Send + 'static,
    let_go: impl FnMut(&BTreeSet<PcKey>),
) -> io::Result<Heard> {
    watch_with(from_app, let_go, Duration::from_millis(tune::SILENCE_MS))
}

fn watch_with(
    from_app: impl Read + Send + 'static,
    mut let_go: impl FnMut(&BTreeSet<PcKey>),
    silence: Duration,
) -> io::Result<Heard> {
    let (send, lines) = channel();
    thread::Builder::new().name("listener".into()).spawn(move || {
        for line in BufReader::new(from_app).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                return;
            }
        }
    })?;
    let mut held = BTreeSet::new();
    let mut silences = 0;
    let mut problem = None;
    loop {
        match lines.recv_timeout(silence) {
            Ok(line) => {
                silences = 0;
                if let Some(now) = from_line(&line) {
                    held = now;
                }
                problem = problem_in(&line).map(str::to_owned).or(problem);
            }
            Err(e) => {
                if !held.is_empty() {
                    let_go(&held);
                    held.clear();
                }
                silences += 1;
                if e == RecvTimeoutError::Disconnected {
                    return Ok(Heard { ending: Ending::Gone, problem });
                }
                if silences >= tune::HANGS_AFTER {
                    return Ok(Heard { ending: Ending::Hangs, problem });
                }
            }
        }
    }
}

/// What to do after the app has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// It was closed, so the guard ends too.
    Stop,
    /// It crashed; start it once more.
    StartAgain,
    /// The person asked for a fresh start.
    StartFresh,
    /// It crashed again right away. Starting it would only repeat that.
    GiveUp,
}

/// What the app ends with when the person wants it to start again.
pub const FRESH: i32 = 64;

/// Decides from the app's exit code. `restarted` says whether this was a
/// second start, and `ran` how long it lasted.
#[must_use]
pub fn judge(ending: Ending, code: Option<i32>, restarted: bool, ran: Duration) -> Next {
    // Task Manager ends programs with 1, and whoever uses it means it.
    if ending == Ending::Gone && code == Some(FRESH) {
        return Next::StartFresh;
    }
    let closed = ending == Ending::Gone && matches!(code, Some(0 | 1));
    match (closed, restarted && ran < Duration::from_secs(tune::RAN_WELL_S)) {
        (true, _) => Next::Stop,
        (false, false) => Next::StartAgain,
        (false, true) => Next::GiveUp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Says lines with pauses in between, then ends.
    struct App(VecDeque<(u64, &'static [u8])>);

    impl Read for App {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            let Some((pause, line)) = self.0.pop_front() else { return Ok(0) };
            thread::sleep(Duration::from_millis(pause));
            into[..line.len()].copy_from_slice(line);
            Ok(line.len())
        }
    }

    fn released(says: &[(u64, &'static [u8])]) -> (Ending, Vec<BTreeSet<PcKey>>) {
        let mut all = Vec::new();
        let app = App(says.iter().copied().collect());
        let heard = watch_with(app, |held| all.push(held.clone()), Duration::from_millis(60)).unwrap();
        (heard.ending, all)
    }

    #[test]
    fn a_crash_in_the_middle_of_a_drag_lets_go_of_the_mouse() {
        let (ending, all) = released(&[(0, b"holding\n"), (0, b"holding 0 8\n")]);
        assert_eq!(ending, Ending::Gone);
        assert_eq!(all, [BTreeSet::from([PcKey::MouseLeft, PcKey::Alt])]);
    }

    #[test]
    fn a_pause_lets_go_once_and_listening_goes_on() {
        let (_, all) = released(&[(0, b"holding 0\n"), (150, b"holding 0\n"), (10, b"holding\n")]);
        assert_eq!(all.len(), 1);
        let (ending, all) = released(&[(0, b"holding 0\n"), (150, b"holding 0\n"), (150, b"holding 1\n")]);
        assert_eq!((ending, all.len()), (Ending::Gone, 3), "a hiccup is not the end");
    }

    #[test]
    fn nothing_held_means_nothing_to_let_go() {
        assert_eq!(released(&[(0, b"holding 3\n"), (0, b"holding\n"), (100, b"noise\n")]).1, []);
    }

    #[test]
    fn endless_silence_counts_as_hanging() {
        let (ending, _) = released(&[(0, b"holding\n"), (60 * 60, b"")]);
        assert_eq!(ending, Ending::Hangs);
    }

    #[test]
    fn the_apps_last_word_is_passed_on() {
        let line = crate::farewell("no folder\r\nto write to").leak().as_bytes();
        let app = App([(0, &b"holding\n"[..]), (0, line)].into());
        let heard = watch_with(app, |_| {}, Duration::from_millis(60)).unwrap();
        assert_eq!(heard.problem.as_deref(), Some("no folder  to write to"));
        assert_eq!(heard.ending, Ending::Gone);
    }

    #[test]
    fn it_starts_the_app_again_only_when_that_makes_sense() {
        let long = Duration::from_secs(600);
        let short = Duration::from_secs(5);
        assert_eq!(judge(Ending::Gone, Some(0), false, long), Next::Stop);
        assert_eq!(judge(Ending::Gone, Some(1), true, short), Next::Stop);
        assert_eq!(judge(Ending::Gone, Some(-1_073_741_819), false, short), Next::StartAgain);
        assert_eq!(judge(Ending::Gone, None, true, short), Next::GiveUp);
        assert_eq!(judge(Ending::Hangs, Some(1), true, long), Next::StartAgain);
    }

    #[test]
    fn a_fresh_start_that_was_asked_for_is_no_crash() {
        let quick = Duration::from_secs(1);
        for restarted in [false, true] {
            assert_eq!(judge(Ending::Gone, Some(FRESH), restarted, quick), Next::StartFresh);
        }
        // Whatever it said before it hung.
        assert_eq!(judge(Ending::Hangs, Some(FRESH), true, quick), Next::GiveUp);
    }
}
