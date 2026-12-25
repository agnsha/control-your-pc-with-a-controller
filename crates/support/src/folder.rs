use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Finds or makes the app's own folder in Documents. Windows can forbid that
/// to new programs, so the folder for program data is the last choice.
/// `documents` is where Windows says that Documents is.
///
/// # Errors
/// If no place works.
pub fn usual_folder(name: &str, documents: Option<PathBuf>) -> io::Result<PathBuf> {
    let plain = std::env::home_dir().map(|home| home.join("Documents"));
    let program_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    first_that_works(name, [documents, plain, program_data].into_iter().flatten().collect())
}

/// A folder from an earlier start wins, so nothing seems lost.
fn first_that_works(name: &str, places: Vec<PathBuf>) -> io::Result<PathBuf> {
    let mut folders: Vec<PathBuf> = places.into_iter().map(|place| place.join(name)).collect();
    folders.sort_by_key(|folder| !folder.is_dir());
    let mut last = io::Error::other("there is no folder to keep files in");
    for folder in folders {
        match writable_folder(folder) {
            Ok(folder) => return Ok(folder),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Makes this folder if needed, and makes sure that files can go into it.
///
/// # Errors
/// If they can't.
pub fn writable_folder(folder: PathBuf) -> io::Result<PathBuf> {
    fs::create_dir_all(&folder)?;
    // Being allowed to make a folder does not mean being allowed to write.
    let probe = folder.join("writing-works");
    fs::write(&probe, "")?;
    fs::remove_file(probe)?;
    Ok(folder)
}

/// Replaces a file in one step, so it is never half written.
///
/// # Errors
/// If the file can't be written.
pub fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    let draft = path.with_extension("new");
    let done = fs::write(&draft, text).and_then(|()| fs::rename(&draft, path));
    if done.is_err() && fs::remove_file(&draft).is_err() {
        // There may be none, for example on a full disk.
    }
    done
}

/// A crash in any thread leaves a note of where it happened. The note holds
/// no typed text, because the app puts none into its error messages.
pub fn write_crash_reports_to(path: PathBuf, version: &'static str) {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if fs::write(&path, format!("{info}\r\nversion {version}\r\n")).is_err() {
            // Nowhere to write to. The app still says that it crashed.
        }
        usual(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_folder_wins_and_a_forbidden_place_is_passed_over() {
        let base = std::env::temp_dir().join(format!("usual-folder-{}", std::process::id()));
        let place = |n: &str| base.join(n);
        fs::create_dir_all(place("b")).unwrap();
        // A file where a folder should be can't be written into.
        fs::write(place("a"), "").unwrap();
        let places = || vec![place("a"), place("b"), place("c")];
        assert_eq!(first_that_works("App", places()).unwrap(), place("b").join("App"));
        fs::remove_dir(place("b").join("App")).unwrap();
        fs::create_dir_all(place("c").join("App")).unwrap();
        assert_eq!(first_that_works("App", places()).unwrap(), place("c").join("App"));
        assert!(first_that_works("App", vec![place("a")]).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
