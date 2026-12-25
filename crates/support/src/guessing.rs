use crate::Newest;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use words::{Guess, Guesser, Request};

/// Guesses words on a thread of its own, so reading the controller never
/// waits for it. Only the newest question is answered.
#[derive(Debug)]
pub struct Guessing {
    questions: Arc<Newest<Request>>,
    answers: Receiver<Guess>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Guessing {
    /// Starts the thread.
    ///
    /// # Errors
    /// If Windows gives no thread.
    pub fn start(guesser: Guesser) -> io::Result<Self> {
        let questions = Arc::new(Newest::new());
        let (send, answers) = channel();
        let asked = Arc::clone(&questions);
        let thread =
            thread::Builder::new().name("guesser".into()).spawn(move || guess(&guesser, &asked, &send))?;
        Ok(Self { questions, answers, thread: Some(thread) })
    }

    /// Asks. An older question that was not looked at yet is forgotten.
    pub fn ask(&self, request: Request) {
        self.questions.put(request);
    }

    /// Answers that have come in.
    pub fn answers(&self) -> impl Iterator<Item = Guess> {
        self.answers.try_iter()
    }
}

impl Drop for Guessing {
    fn drop(&mut self) {
        self.questions.close();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            // The crash report has been written already.
        }
    }
}

fn guess(guesser: &Guesser, questions: &Newest<Request>, answers: &Sender<Guess>) {
    while let Some(request) = questions.wait() {
        if answers.send(guesser.answer(&request)).is_err() {
            return;
        }
    }
}
