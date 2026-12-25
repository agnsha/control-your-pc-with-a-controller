//! The app's folder: settings, notes and the list of buttons.

use crate::settings::Settings;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::SystemTime;

const FOLDER: &str = "Controller app";
const BUTTONS: &str = include_str!("buttons.txt");

/// Where everything is kept.
#[derive(Clone, Debug)]
pub struct Files {
    folder: PathBuf,
    settings_from: Option<SystemTime>,
}

impl Files {
    /// Finds or makes the folder.
    ///
    /// # Errors
    /// If there is no place to write to.
    pub fn in_usual_place() -> io::Result<Self> {
        Self::at(support::usual_folder(FOLDER)?)
    }

    fn at(folder: PathBuf) -> io::Result<Self> {
        let files = Self { folder, settings_from: None };
        if !files.settings().exists() {
            fs::write(files.settings(), Settings::default().to_text())?;
        }
        // Written every time, so it always fits this version.
        fs::write(files.buttons(), BUTTONS.replace('\n', "\r\n"))?;
        Ok(files)
    }

    /// The settings file.
    #[must_use]
    pub fn settings(&self) -> PathBuf {
        self.folder.join("settings.txt")
    }

    /// The list of what each button does.
    #[must_use]
    pub fn buttons(&self) -> PathBuf {
        self.folder.join("what the buttons do.txt")
    }

    /// Notes about controllers and speed, never about what was typed.
    #[must_use]
    pub fn log(&self) -> PathBuf {
        self.folder.join("notes for problems.txt")
    }

    /// Where a crash is described.
    #[must_use]
    pub fn crash_report(&self) -> PathBuf {
        self.folder.join("crash.txt")
    }

    /// The settings, if they changed since the last time, and something to
    /// tell the person when a line makes no sense.
    pub fn new_settings(&mut self) -> Option<(Settings, Option<String>)> {
        let from = fs::metadata(self.settings()).and_then(|about| about.modified()).ok()?;
        if self.settings_from.replace(from) == Some(from) {
            return None;
        }
        // An editor can still be writing. Then the next look gets it.
        let text = fs::read_to_string(self.settings()).ok()?;
        let (settings, wrong) = Settings::from_text(&text);
        let complaint = wrong.first().map(|line| {
            format!("Line {line} of settings.txt makes no sense, so the usual value counts there.")
        });
        Some((settings, complaint))
    }

    /// Writes changed settings.
    ///
    /// # Errors
    /// If the file can't be written.
    pub fn keep_settings(&mut self, settings: Settings) -> io::Result<()> {
        support::replace_file(&self.settings(), &settings.to_text())?;
        self.settings_from = fs::metadata(self.settings())?.modified().ok();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_when_they_change_and_only_then() {
        let folder = std::env::temp_dir().join(format!("controller-app-{}", std::process::id()));
        let mut files = Files::at(support::writable_folder(folder.clone()).unwrap()).unwrap();
        assert_eq!(files.new_settings(), Some((Settings::default(), None)));
        assert_eq!(files.new_settings(), None);

        let quiet = Settings { rumble: false, ..Settings::default() };
        files.keep_settings(quiet).unwrap();
        assert_eq!(files.new_settings(), None, "its own change is no news");

        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        fs::write(files.settings(), "rumble = maybe\r\nscroll speed = 2\r\n").unwrap();
        fs::File::options().write(true).open(files.settings()).unwrap().set_modified(later).unwrap();
        let (settings, complaint) = files.new_settings().unwrap();
        assert_eq!(settings.brain.scroll_speed, 2.0);
        assert!(complaint.unwrap().contains("Line 1"));

        // A second start leaves the person's settings alone.
        drop(Files::at(folder.clone()).unwrap());
        assert!(fs::read_to_string(folder.join("settings.txt")).unwrap().contains("maybe"));
        fs::remove_dir_all(folder).unwrap();
    }
}
