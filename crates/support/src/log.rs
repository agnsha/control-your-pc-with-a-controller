use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// Bytes. A longer log starts over the next time the app starts.
const LONGEST: u64 = 256 * 1024;

/// Notes about what the app met, to look into problems later.
///
/// Never put in what somebody typed, or the names of windows.
#[derive(Clone, Debug)]
pub struct Log(Arc<(Instant, Mutex<File>)>);

impl Log {
    /// Goes on with the file, or starts it over when it has grown long.
    ///
    /// # Errors
    /// If it can't be written.
    pub fn open(path: &Path) -> io::Result<Self> {
        let is_long = fs::metadata(path).is_ok_and(|about| about.len() > LONGEST);
        let mut choices = OpenOptions::new();
        if is_long {
            choices.write(true).truncate(true);
        } else {
            choices.append(true);
        }
        Ok(Self(Arc::new((Instant::now(), Mutex::new(choices.create(true).open(path)?)))))
    }

    /// Adds one line, with the seconds since the start.
    pub fn add(&self, line: &str) {
        let (began, file) = &*self.0;
        let line = format!("{:9.2}  {line}\r\n", began.elapsed().as_secs_f32());
        if file.lock().unwrap_or_else(PoisonError::into_inner).write_all(line.as_bytes()).is_err() {
            // Notes are not worth stopping for.
        }
    }
}
