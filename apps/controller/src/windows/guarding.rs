use super::{AGAIN, NAME, RUN};
use guard::{Ending, Next, judge, watch};
use sender::{Sender, WindowsOutlet};
use std::error::Error;
use std::ffi::OsString;
use std::process::{Command, Stdio};
use std::time::Instant;

/// Runs the app as a second process and stays until it ends.
pub fn run(words: &[OsString]) -> Result<(), Box<dyn Error>> {
    let Ok(only_one) = desktop::OnlyOne::claim("ControllerAppIsRunning") else {
        // Starting it once more means that the person looks for it.
        if desktop::show_the_other() {
            return Ok(());
        }
        return Err("It is running already. Its icon is near the clock, maybe behind the small arrow.".into());
    };
    let app = std::env::current_exe()?;
    let mut restarted = false;
    loop {
        let mut start = Command::new(&app);
        start.arg(RUN).args(restarted.then_some(AGAIN)).args(words).stdout(Stdio::piped());
        let began = Instant::now();
        let mut running = start.spawn()?;
        let from_app = running.stdout.take().ok_or("the app can't be heard")?;
        let heard = watch(from_app, |held| {
            Sender::new(WindowsOutlet::default()).let_go_of(held);
        })?;
        if heard.ending == Ending::Hangs {
            running.kill()?;
        }
        let code = running.wait()?.code();
        if let Some(problem) = heard.problem {
            return Err(problem.into());
        }
        match judge(heard.ending, code, restarted, began.elapsed()) {
            Next::Stop => return Ok(()),
            Next::StartAgain => restarted = true,
            Next::StartFresh => restarted = false,
            Next::GiveUp => {
                // Whoever starts it again while this message is still open
                // means it.
                drop(only_one);
                desktop::say(
                    NAME,
                    "The app stopped working twice, so it was not started again.\n\n\
                     What went wrong is in crash.txt, in the folder Controller app in Documents.",
                );
                return Ok(());
            }
        }
    }
}
