//! Saves the floating pictures as files, to look at them.
//! `cargo run -p screen --example floating -- FOLDER`
#![allow(clippy::unwrap_used)] // A tool for looking, not part of the app.

use brain::{Method, Typist};
use model::PadFamily;
use screen::{ButtonNames, Floating, Mood};

fn main() {
    let folder = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
    let names = ButtonNames(PadFamily::DualShock4);
    let mut floating = Floating::new().unwrap();
    let save = |floating: &Floating, name: &str| {
        std::fs::write(folder.join(name), floating.canvas().png().unwrap()).unwrap();
    };
    floating.keyboard(&Typist::new(Method::GyroSwipe, 2).view(), names, 900.0);
    save(&floating, "keyboard.png");
    floating.quick(names, Some(1), 1.5);
    save(&floating, "quick.png");
    floating.sign("Controller on. Triangle opens the keyboard.", Mood::Moving, 1.5);
    save(&floating, "sign.png");
    floating.sign(
        "This window runs as administrator, so Windows blocks the controller there.",
        Mood::Warning,
        1.5,
    );
    save(&floating, "warning.png");
    floating.icon(128, Mood::Moving);
    save(&floating, "icon.png");
}
