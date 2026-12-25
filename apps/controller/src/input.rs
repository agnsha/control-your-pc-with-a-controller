//! The input thread: reads the controller, decides and sends, over and over.

use crate::session::{Session, Show, Told, Wish};
use brain::Habits;
use guard::Heart;
use model::tuning::showing;
use model::{MenuStep, PadEvent};
use sender::Outlet;
use std::sync::mpsc::{Receiver, Sender as Queue, TryRecvError};
use std::time::{Duration, Instant};
use support::{Guessing, Log, Newest, Source};

/// What the thread needs besides the session.
pub struct Around<'a> {
    /// Settings and news from the desktop thread. It ends when this does.
    pub told: Receiver<Told>,
    /// The word guesser.
    pub guessing: Guessing,
    /// Signs of life for the guard.
    pub heart: Heart,
    /// Where the desktop thread picks up what to show.
    pub show: &'a Newest<Show>,
    /// Where it picks up what was learned, to write it down.
    pub learned: &'a Newest<Habits>,
    /// Where it picks up which shortcut to open.
    pub open: &'a Newest<u8>,
    /// Steps of the quick menu for that thread, every one in order.
    pub steps: Queue<MenuStep>,
    /// Tells it that there is something.
    pub wake: &'a dyn Fn(),
    /// Notes for later.
    pub log: Option<Log>,
}

/// Why the thread ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The desktop thread hung up.
    Quit,
    /// The other process is no longer there.
    GuardIsGone,
}

/// Runs until one of these happens. The session, and with it every held key,
/// is let go before this returns.
pub fn run<O: Outlet>(mut session: Session<O>, mut source: Source, mut around: Around<'_>) -> Ending {
    let mut events: Vec<PadEvent> = Vec::new();
    let mut shown: Option<Show> = None;
    let mut last_look = Instant::now();
    loop {
        source.rest(session.rests(source.now_us()));
        source.wait(&mut events);
        let now_us = source.now_us();
        for event in events.drain(..) {
            let when_us = if let PadEvent::Record(record) = &event { record.time_us } else { now_us };
            let wishes = session.take(Told::Pad(event), when_us);
            around.grant(wishes, &mut source);
        }
        let guesses: Vec<_> = around.guessing.answers().collect();
        for guess in guesses {
            let wishes = session.take(Told::Guess(guess), now_us);
            around.grant(wishes, &mut source);
        }
        loop {
            match around.told.try_recv() {
                Ok(told) => {
                    let wishes = session.take(told, now_us);
                    around.grant(wishes, &mut source);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if let Some(habits) = session.learned(now_us, true) {
                        around.learned.put(habits);
                    }
                    return Ending::Quit;
                }
            }
        }
        session.look_around(now_us);
        if !around.heart.beat(session.held(), now_us) {
            // Somebody has ended the guard, and that means the app. Without a
            // guard a crash could leave keys stuck, and a second copy could
            // be started.
            return Ending::GuardIsGone;
        }
        // Showing comes last, and never while the last picture waits.
        let due = last_look.elapsed() >= Duration::from_micros(showing::PICTURE_EVERY_US);
        if due && around.show.is_empty() {
            last_look = Instant::now();
            if let Some(habits) = session.learned(now_us, false) {
                around.learned.put(habits);
            }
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
    fn grant(&self, wishes: Vec<Wish>, source: &mut Source) {
        for wish in wishes {
            match wish {
                Wish::Ask(request) => self.guessing.ask(request),
                Wish::Feel(pad, feel) => source.feel(pad, feel),
                Wish::Open(which) => {
                    self.open.put(which);
                    (self.wake)();
                }
                Wish::Menu(step) => {
                    // A thread that is gone has no menu to show.
                    if self.steps.send(step).is_err() {
                        continue;
                    }
                    (self.wake)();
                }
                Wish::Log(line) => {
                    if let Some(log) = &self.log {
                        log.add(&line);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use model::{Button, PcKey};
    use pretend::PadScript;
    use recorder::Entry;
    use sender::Stroke;
    use std::io::{self, Write};
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use words::Guesser;

    #[derive(Clone, Default)]
    struct Pretend(Arc<Mutex<Vec<Stroke>>>);

    impl Outlet for Pretend {
        fn send(&mut self, strokes: &[Stroke]) -> usize {
            self.0.lock().unwrap().extend_from_slice(strokes);
            strokes.len()
        }
        fn carry_window(&mut self, _: (i32, i32), _: (i32, i32)) {}
        fn pointer(&self) -> Option<(i32, i32)> {
            Some((10, 10))
        }
    }

    /// A line to the guard that can be cut.
    #[derive(Clone, Default)]
    struct Line(Arc<Mutex<(Vec<u8>, bool)>>);

    impl Write for Line {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let mut line = self.0.lock().unwrap();
            if line.1 {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            line.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Holds the trigger for good, then ends the thread in one of two ways.
    fn run_and_end(cut_the_line: bool) -> (Ending, Vec<Stroke>, String) {
        let mut script = PadScript::new();
        script.wait_ms(20).down(Button::Bottom).wait_ms(20_000);
        let played = script.take().into_iter().map(Entry::Reading).collect();
        let (outlet, line) = (Pretend::default(), Line::default());
        let (tell, told) = channel();
        let thread = {
            let (outlet, line) = (outlet.clone(), line.clone());
            thread::spawn(move || {
                let session = Session::new(outlet, Settings::default(), Arc::default(), |_| None);
                let around = Around {
                    told,
                    guessing: Guessing::start(Guesser::english().unwrap()).unwrap(),
                    heart: Heart::start(line).unwrap(),
                    show: &Newest::new(),
                    learned: &Newest::new(),
                    open: &Newest::new(),
                    steps: channel().0,
                    wake: &|| {},
                    log: None,
                };
                run(session, Source::open(Some(played)).unwrap(), around)
            })
        };
        thread::sleep(Duration::from_millis(300));
        if cut_the_line {
            line.0.lock().unwrap().1 = true;
        } else {
            drop(tell);
        }
        let ending = thread.join().unwrap();
        let said = String::from_utf8(line.0.lock().unwrap().0.clone()).unwrap();
        let sent = outlet.0.lock().unwrap().clone();
        (ending, sent, said)
    }

    #[test]
    fn however_it_ends_the_mouse_button_is_let_go() {
        for (cut, wanted) in [(false, Ending::Quit), (true, Ending::GuardIsGone)] {
            let (ending, sent, said) = run_and_end(cut);
            assert_eq!(ending, wanted);
            let click = |down| Stroke::Key(PcKey::MouseLeft, down);
            assert_eq!(sent, [click(true), click(false)]);
            assert!(said.contains("holding 0\n"), "the guard knew what was held: {said}");
        }
    }
}
