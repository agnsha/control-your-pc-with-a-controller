//! Measures how fast each way of typing with a controller is.
//!
//! It never types or clicks in other programs.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod engine;
mod files;
mod flow;
mod settings;
mod window;

use files::Files;
use std::error::Error;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            window::show_problem(&e.to_string());
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let files = Files::in_usual_place(documents())?;
    support::write_crash_reports_to(files.crash_report(), env!("CARGO_PKG_VERSION"));
    window::run(files, recording_to_play()?)
}

#[cfg(windows)]
fn documents() -> Option<std::path::PathBuf> {
    desktop::documents()
}

#[cfg(not(windows))]
const fn documents() -> Option<std::path::PathBuf> {
    None
}

/// `typing-test --play FILE` plays a recording instead of reading a
/// controller, to look into something that went wrong.
fn recording_to_play() -> Result<Option<Vec<recorder::Entry>>, Box<dyn Error>> {
    let mut words = std::env::args_os().skip(1);
    match (words.next(), words.next()) {
        (None, _) => Ok(None),
        (Some(flag), Some(file)) if flag == "--play" => {
            Ok(Some(recorder::read(&std::fs::read_to_string(file)?)?))
        }
        (Some(_), _) => {
            Err("Start it without anything after its name, or with --play and a recording.".into())
        }
    }
}
