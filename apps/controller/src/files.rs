//! The app's folder: settings, notes and the list of buttons.

use crate::menu::Counts;
use crate::settings::Choices;
use crate::troubles::Trouble;
use brain::Habits;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const FOLDER: &str = "Controller app";
const BUTTONS: &str = include_str!("buttons.txt");

/// Where everything is kept.
#[derive(Clone, Debug)]
pub struct Files {
    folder: PathBuf,
    settings_from: Option<SystemTime>,
    last_good: Choices,
    /// The settings file is no text.
    unreadable: bool,
    /// The lines of the settings file that made no sense when it was read.
    pub wrong_lines: Vec<usize>,
}

impl Files {
    /// Finds or makes the folder.
    ///
    /// # Errors
    /// If there is no place to write to.
    pub fn in_usual_place(documents: Option<PathBuf>) -> io::Result<Self> {
        support::usual_folder(FOLDER, documents).map(Self::at)
    }

    fn at(folder: PathBuf) -> Self {
        let files = Self {
            folder,
            settings_from: None,
            last_good: Choices::default(),
            unreadable: false,
            wrong_lines: Vec::new(),
        };
        // The list is written every time, so it always fits this version.
        let mut texts = vec![(files.buttons(), BUTTONS.replace('\n', "\r\n"))];
        if !files.settings().exists() {
            texts.push((files.settings(), Choices::default().to_text()));
        }
        for (path, text) in texts {
            if fs::write(path, text).is_err() {
                // The app works without them, for example while another
                // program has one open.
            }
        }
        files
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

    /// What was learned about the person's flicks and clicks. Only numbers.
    #[must_use]
    pub fn learned(&self) -> PathBuf {
        self.folder.join("what it learned.txt")
    }

    /// Reads it. A damaged one is put aside and learning begins again.
    #[must_use]
    pub fn habits(&self) -> (Habits, Option<Trouble>) {
        let bytes = match fs::read(self.learned()) {
            Ok(bytes) => bytes,
            // The first start, or somebody deleted it.
            Err(_) => return (Habits::default(), None),
        };
        if let Some(habits) = std::str::from_utf8(&bytes).ok().and_then(Habits::from_text) {
            return (habits, None);
        }
        put_aside(&self.learned());
        (Habits::default(), Some(Trouble::LearnedDamaged))
    }

    /// Where all of it is.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Writes it, or removes the file when there is nothing to know.
    ///
    /// # Errors
    /// If the file can't be written.
    pub fn keep_habits(&self, habits: &Habits) -> io::Result<()> {
        if habits.is_empty() {
            return match fs::remove_file(self.learned()) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        support::replace_file(&self.learned(), &habits.to_text())
    }

    /// How often each thing in the quick menu was chosen.
    fn menu(&self) -> PathBuf {
        self.folder.join("what the menu shows first.txt")
    }

    #[must_use]
    pub fn menu_used(&self) -> Counts {
        Counts::from_text(&fs::read_to_string(self.menu()).unwrap_or_default())
    }

    pub fn keep_menu_used(&self, used: &Counts) {
        if support::replace_file(&self.menu(), &used.to_text()).is_err() {
            // The order is only a help.
        }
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

    /// The settings, if they changed since the last time, and what is wrong
    /// with the file.
    pub fn new_settings(&mut self) -> Option<(Choices, Option<Trouble>)> {
        let from = fs::metadata(self.settings()).and_then(|about| about.modified()).ok()?;
        if self.settings_from.replace(from) == Some(from) {
            return None;
        }
        let Ok(bytes) = fs::read(self.settings()) else {
            // Another program holds it for a moment. Try again next time.
            self.settings_from = None;
            return None;
        };
        self.wrong_lines.clear();
        let text = as_text(&bytes);
        self.unreadable = text.is_none();
        let Some(text) = text else {
            return Some((self.last_good.clone(), Some(Trouble::SettingsUnreadable)));
        };
        let (settings, wrong) = Choices::from_text(&text, &self.last_good);
        self.last_good.clone_from(&settings);
        self.wrong_lines.clone_from(&wrong);
        Some((settings, (!wrong.is_empty()).then_some(Trouble::SettingsLine)))
    }

    /// Writes changed settings. A file that is no text is put aside first.
    ///
    /// # Errors
    /// If the file can't be written.
    pub fn keep_settings(&mut self, settings: &Choices) -> io::Result<()> {
        self.last_good.clone_from(settings);
        if std::mem::take(&mut self.unreadable) {
            put_aside(&self.settings());
        }
        support::replace_file(&self.settings(), &settings.to_text())?;
        self.settings_from = fs::metadata(self.settings())?.modified().ok();
        Ok(())
    }
}

/// Keeps a damaged file beside the new one, for whoever wants to save
/// something out of it.
fn put_aside(file: &Path) {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    if fs::rename(file, file.with_file_name(format!("{name} (damaged).txt"))).is_err() {
        // The new one is written over it.
    }
}

/// Text as Notepad saves it: UTF-8, or either kind of UTF-16.
fn as_text(bytes: &[u8]) -> Option<String> {
    let units = |of: fn([u8; 2]) -> u16| {
        let pairs = bytes.get(2..).unwrap_or_default().as_chunks::<2>().0;
        pairs.iter().map(|pair| of(*pair)).collect::<Vec<u16>>()
    };
    match bytes {
        [0xFF, 0xFE, ..] => String::from_utf16(&units(u16::from_le_bytes)).ok(),
        [0xFE, 0xFF, ..] => String::from_utf16(&units(u16::from_be_bytes)).ok(),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keeps others from reading the file, until the answer is dropped.
    #[cfg(windows)]
    fn hold(file: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::File::options().read(true).share_mode(0).open(file).unwrap()
    }

    /// Elsewhere a folder takes its place, with the same time on it.
    #[cfg(not(windows))]
    fn hold(file: &Path) -> impl Drop {
        struct Held(PathBuf);
        impl Drop for Held {
            fn drop(&mut self) {
                fs::remove_dir(&self.0).unwrap();
                fs::rename(self.0.with_extension("aside"), &self.0).unwrap();
            }
        }
        let when = fs::metadata(file).unwrap().modified().unwrap();
        fs::rename(file, file.with_extension("aside")).unwrap();
        fs::create_dir(file).unwrap();
        fs::File::open(file).unwrap().set_modified(when).unwrap();
        Held(file.to_owned())
    }

    #[test]
    fn settings_are_read_when_they_change_and_only_then() {
        let folder = std::env::temp_dir().join(format!("controller-app-{}", std::process::id()));
        if fs::remove_dir_all(&folder).is_err() {
            // Nothing is left from an earlier run.
        }
        let mut files = Files::at(support::writable_folder(folder.clone()).unwrap());
        assert_eq!(files.new_settings(), Some((Choices::default(), None)));
        assert_eq!(files.new_settings(), None);

        let mut quiet = Choices::default();
        quiet.usual.rumble = false;
        files.keep_settings(&quiet).unwrap();
        assert_eq!(files.new_settings(), None, "its own change is no news");
        assert!(fs::read_to_string(files.settings()).unwrap().contains("rumble = off"));

        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        fs::write(files.settings(), "rumble = maybe\r\nscroll speed = 2\r\n").unwrap();
        fs::File::options().write(true).open(files.settings()).unwrap().set_modified(later).unwrap();
        let (settings, complaint) = files.new_settings().unwrap();
        assert_eq!(settings.usual.brain.scroll_speed, 2.0);
        assert_eq!(complaint, Some(Trouble::SettingsLine));

        // Whatever kind of text an editor makes of it.
        let write = |bytes: &[u8], seconds| {
            fs::write(files.settings(), bytes).unwrap();
            let file = fs::File::options().write(true).open(files.settings()).unwrap();
            file.set_modified(later + std::time::Duration::from_secs(seconds)).unwrap();
        };
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("scroll speed = 3".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        write(&utf16, 5);
        let mut files = files.clone();
        assert_eq!(files.new_settings().unwrap().0.usual.brain.scroll_speed, 3.0);
        let the_other: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain("scroll speed = 4".encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        write(&the_other, 7);
        assert_eq!(files.new_settings().unwrap().0.usual.brain.scroll_speed, 4.0);
        write(&[0x80, 0xFE, 0x00, 0x9F], 10);
        let (settings, complaint) = files.new_settings().unwrap();
        assert_eq!(settings.usual.brain.scroll_speed, 4.0, "garbage changes nothing");
        assert_eq!(complaint, Some(Trouble::SettingsUnreadable));
        files.keep_settings(&settings).unwrap();
        assert!(folder.join("settings (damaged).txt").exists(), "nothing of the person's is thrown away");
        assert_eq!(files.new_settings(), None);
        write(b"rumble = maybe", 15);

        // Another program can hold the file for a moment.
        let settings = files.settings();
        let held = hold(&settings);
        assert_eq!(files.new_settings(), None);
        drop(held);
        assert!(files.new_settings().is_some(), "it is read as soon as that works");

        // What was learned comes and goes.
        assert_eq!(files.habits(), (Habits::default(), None));
        let learned = Habits::from_text("habits 1\npushes 0.5 0 0 0 0 0 0\n").unwrap();
        files.keep_habits(&learned).unwrap();
        assert_eq!(files.habits(), (learned, None));
        files.keep_habits(&Habits::default()).unwrap();
        files.keep_habits(&Habits::default()).unwrap();
        assert!(!files.learned().exists());
        for garbage in [&b"garbage"[..], &[0xFF, 0xFE, 0x00], b""] {
            fs::write(files.learned(), garbage).unwrap();
            assert_eq!(files.habits(), (Habits::default(), Some(Trouble::LearnedDamaged)));
            assert_eq!(files.habits(), (Habits::default(), None), "it is told once");
        }
        assert_eq!(fs::read(folder.join("what it learned (damaged).txt")).unwrap(), b"");

        // A second start leaves the person's settings alone.
        drop(Files::at(folder.clone()));
        // Even when the list of buttons can't be written.
        fs::remove_file(folder.join("what the buttons do.txt")).unwrap();
        fs::create_dir(folder.join("what the buttons do.txt")).unwrap();
        drop(Files::at(folder.clone()));
        assert!(fs::read_to_string(folder.join("settings.txt")).unwrap().contains("maybe"));
        fs::remove_dir_all(folder).unwrap();
    }
}
