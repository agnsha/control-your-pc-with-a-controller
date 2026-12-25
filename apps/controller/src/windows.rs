//! Starts the app on Windows.

mod app;
mod guarding;
mod own_voice;
mod panel;
mod shelf;
mod speaking;

use std::io::Write;
use std::process::ExitCode;

/// The name in messages.
const NAME: &str = "Controller app";
/// Tells the second process that it is the app and not the guard.
const RUN: &str = "--run";
/// Tells the app to begin without its window, as when Windows starts it.
const QUIET: &str = "--quiet";
/// Tells the app that it crashed before.
const AGAIN: &str = "--again";

pub fn main() -> ExitCode {
    desktop::see_real_pixels();
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    let is_app = words.first().is_some_and(|word| word == RUN);
    let result = if is_app { app::run(words.get(1..).unwrap_or_default()) } else { guarding::run(&words) };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if is_app => {
            let last_word = std::io::stdout().write_all(guard::farewell(&e.to_string()).as_bytes());
            if last_word.is_err() {
                // The guard is gone, so there is nobody to tell.
            }
            ExitCode::FAILURE
        }
        Err(e) => {
            desktop::say(NAME, &format!("The app can't go on.\n\n{e}"));
            ExitCode::FAILURE
        }
    }
}
