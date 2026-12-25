//! Starts the app on Windows.

mod app;
mod guarding;

use std::process::ExitCode;

/// The name in messages.
const NAME: &str = "Controller app";
/// Tells the second process that it is the app and not the guard.
const RUN: &str = "--run";
/// Tells the app that it crashed before.
const AGAIN: &str = "--again";

pub fn main() -> ExitCode {
    desktop::see_real_pixels();
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    let is_app = words.first().is_some_and(|word| word == RUN);
    let result = if is_app { app::run(words.get(1..).unwrap_or_default()) } else { guarding::run(&words) };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            desktop::say(NAME, &format!("The app can't go on.\n\n{e}"));
            ExitCode::FAILURE
        }
    }
}
