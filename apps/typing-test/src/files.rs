//! The folder with results, settings and recordings.

use crate::settings::Settings;
use recorder::Recorder;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use trial::Row;

const FOLDER: &str = "Controller typing test";

/// Where everything is kept.
#[derive(Clone, Debug)]
pub struct Files {
    folder: PathBuf,
}

/// What was found at the start.
#[derive(Debug)]
pub struct Found {
    /// The settings, or the usual ones.
    pub settings: Settings,
    /// Rounds from earlier.
    pub rows: Vec<Row>,
    /// Something the person should know.
    pub notice: Option<String>,
}

impl Files {
    /// Makes a folder in Documents. Windows can forbid that to new programs,
    /// so the folder for program data is the second choice.
    ///
    /// # Errors
    /// If neither works.
    pub fn in_usual_place() -> io::Result<Self> {
        let documents = std::env::home_dir().map(|home| home.join("Documents"));
        let program_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let mut last = io::Error::other("there is no folder to keep results in");
        for place in [documents, program_data].into_iter().flatten() {
            match Self::at(place.join(FOLDER)) {
                Ok(files) => return Ok(files),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// Where it is, for the screen.
    #[must_use]
    pub fn place(&self) -> String {
        self.folder.display().to_string()
    }

    /// Uses this folder.
    ///
    /// # Errors
    /// If it can't be made.
    pub fn at(folder: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        // Being allowed to make a folder does not mean being allowed to write.
        let probe = folder.join("writing-works");
        fs::write(&probe, "")?;
        fs::remove_file(probe)?;
        Ok(Self { folder })
    }

    fn results(&self) -> PathBuf {
        self.folder.join("results.csv")
    }

    fn settings(&self) -> PathBuf {
        self.folder.join("settings.txt")
    }

    /// Where a crash is described.
    #[must_use]
    pub fn crash_report(&self) -> PathBuf {
        self.folder.join("crash.txt")
    }

    /// Reads what is there. A damaged results file is set aside, not lost.
    #[must_use]
    pub fn load(&self) -> Found {
        let mut notes = Vec::new();
        let settings = match fs::read_to_string(self.settings()) {
            Ok(text) => {
                let (settings, wrong) = Settings::from_text(&text);
                if let Some(line) = wrong.first() {
                    notes.push(format!("Line {line} of settings.txt makes no sense, so it was skipped."));
                }
                settings
            }
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    notes.push(format!("settings.txt can't be read: {e}"));
                }
                Settings::default()
            }
        };
        let rows = match fs::read_to_string(self.results()) {
            Ok(text) => trial::read_rows(&text).unwrap_or_else(|bad| {
                let aside = self.folder.join("results-damaged.csv");
                notes.push(match fs::rename(self.results(), &aside) {
                    Ok(()) => format!("{bad}, so it was set aside as results-damaged.csv."),
                    Err(e) => format!("{bad}, and it can't be set aside: {e}"),
                });
                Vec::new()
            }),
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    notes.push(format!("results.csv can't be read: {e}"));
                }
                Vec::new()
            }
        };
        Found { settings, rows, notice: (!notes.is_empty()).then(|| notes.join(" ")) }
    }

    /// Adds one round to the results.
    ///
    /// # Errors
    /// If the file can't be written, for example while Excel has it open.
    pub fn add_row(&self, row: &Row) -> io::Result<()> {
        let mut file = OpenOptions::new().create(true).append(true).open(self.results())?;
        let is_new = file.metadata()?.len() == 0;
        file.write_all(trial::write_row(row, is_new).as_bytes())
    }

    /// Replaces the settings file in one step, so it is never half written.
    ///
    /// # Errors
    /// If the file can't be written.
    pub fn keep_settings(&self, settings: Settings) -> io::Result<()> {
        let draft = self.folder.join("settings.new");
        fs::write(&draft, settings.to_text())?;
        fs::rename(draft, self.settings())
    }

    /// Starts a recording with the date and time in its name.
    ///
    /// # Errors
    /// If the file can't be made.
    pub fn new_recording(&self) -> io::Result<Recorder> {
        let name = chrono::Local::now().format("movements %Y-%m-%d %H-%M-%S.txt").to_string();
        Recorder::start(&self.folder.join(name))
    }
}

/// Today in the PC's own time zone.
#[must_use]
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use trial::Tally;

    fn fresh(name: &str) -> Files {
        let folder = std::env::temp_dir().join(format!("typing-test-{name}-{}", std::process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).unwrap();
        }
        Files::at(folder).unwrap()
    }

    fn row(day: u32) -> Row {
        let round = Tally { phrases: 3, seconds: 60.0, letters: 100, compared: 100, wrong: 1, erased: 25 };
        Row::new("2026-12-25", 1, day, brain::Method::GyroSwipe, &round, "Pad")
    }

    #[test]
    fn a_first_start_finds_nothing_and_complains_about_nothing() {
        let found = fresh("first").load();
        assert_eq!((found.settings, found.rows.len(), found.notice), (Settings::default(), 0, None));
    }

    #[test]
    fn rounds_and_settings_are_there_next_time() {
        let files = fresh("again");
        files.add_row(&row(1)).unwrap();
        files.add_row(&row(2)).unwrap();
        let settings = Settings { person: 4, ..Settings::default() };
        files.keep_settings(settings).unwrap();
        files.keep_settings(settings).unwrap();
        let found = files.load();
        assert_eq!(found.rows, [row(1), row(2)]);
        assert_eq!(found.settings, settings);
        assert_eq!(found.notice, None);
    }

    #[test]
    fn a_damaged_results_file_is_set_aside_and_never_lost() {
        let files = fresh("damaged");
        fs::write(files.results(), "heading\nnonsense\n").unwrap();
        let found = files.load();
        assert!(found.notice.unwrap().contains("line 2"));
        assert_eq!(
            fs::read_to_string(files.folder.join("results-damaged.csv")).unwrap(),
            "heading\nnonsense\n"
        );
        files.add_row(&row(1)).unwrap();
        assert_eq!(files.load().rows.len(), 1);
    }
}
