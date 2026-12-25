//! Measures how fast each way of typing with a controller is.
//!
//! It never types or clicks in other programs.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod engine;
mod files;
mod flow;
mod settings;
mod source;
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
    let files = Files::in_usual_place()?;
    write_crash_reports_to(files.crash_report());
    window::run(files, recording_to_play()?)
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

/// A crash in any thread leaves a note of where it happened. The note holds
/// no typed text, because the app puts none into its error messages.
fn write_crash_reports_to(path: std::path::PathBuf) {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format!("{}\r\nversion {}\r\n", info, env!("CARGO_PKG_VERSION"));
        if std::fs::write(&path, report).is_err() {
            // Nowhere to write to. The window still says that it crashed.
        }
        usual(info);
    }));
}
