use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Makes the app's own folder in Documents. Windows can forbid that to new
/// programs, so the folder for program data is the second choice.
///
/// # Errors
/// If neither works.
pub fn usual_folder(name: &str) -> io::Result<PathBuf> {
    let documents = std::env::home_dir().map(|home| home.join("Documents"));
    let program_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let mut last = io::Error::other("there is no folder to keep files in");
    for place in [documents, program_data].into_iter().flatten() {
        match writable_folder(place.join(name)) {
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
    fs::write(&draft, text)?;
    fs::rename(draft, path)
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
