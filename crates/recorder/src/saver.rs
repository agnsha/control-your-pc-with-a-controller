use crate::Entry;
use crate::format::{FIRST_LINE, write_line};
use model::tuning::recording as tune;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};

/// Why a recording ended before it was asked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// The disk could not keep up.
    DiskTooSlow,
    /// The file could not be written, or reached its largest size.
    FileEnded,
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::DiskTooSlow => "recording stopped: the disk is too slow",
            Self::FileEnded => "recording stopped: the file is full or can't be written",
        })
    }
}
impl std::error::Error for Stopped {}

/// Writes a recording from a thread of its own, so input never waits for a disk.
#[derive(Debug)]
pub struct Recorder {
    queue: SyncSender<Entry>,
    writer: JoinHandle<io::Result<()>>,
}

impl Recorder {
    /// Starts a new file. An existing one is never overwritten.
    ///
    /// # Errors
    /// If the file exists already or cannot be made.
    pub fn start(path: &Path) -> io::Result<Self> {
        let file = File::create_new(path)?;
        let (queue, waiting) = sync_channel(tune::QUEUE);
        let writer =
            thread::Builder::new().name("recorder".into()).spawn(move || write_all(file, &waiting))?;
        Ok(Self { queue, writer })
    }

    /// Adds one entry without waiting.
    ///
    /// # Errors
    /// If recording has ended. Nothing more should be sent.
    pub fn add(&self, entry: Entry) -> Result<(), Stopped> {
        self.queue.try_send(entry).map_err(|e| match e {
            TrySendError::Full(_) => Stopped::DiskTooSlow,
            TrySendError::Disconnected(_) => Stopped::FileEnded,
        })
    }

    /// Writes what is left and closes the file.
    ///
    /// # Errors
    /// If the file could not be written completely.
    pub fn finish(self) -> io::Result<()> {
        drop(self.queue);
        self.writer.join().unwrap_or_else(|_| Err(io::Error::other("the recorder crashed")))
    }
}

fn write_all(file: File, waiting: &Receiver<Entry>) -> io::Result<()> {
    let mut file = BufWriter::new(file);
    writeln!(file, "{FIRST_LINE}")?;
    let mut written = 0;
    let mut line = String::new();
    for entry in waiting {
        line.clear();
        write_line(&entry, &mut line);
        written += line.len() as u64;
        if written > tune::LARGEST_FILE {
            break;
        }
        file.write_all(line.as_bytes())?;
    }
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{PadId, PadRecord};

    fn fresh_path(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("pad-recording-{name}-{}.txt", std::process::id()));
        if path.exists() {
            std::fs::remove_file(&path).unwrap();
        }
        path
    }

    #[test]
    fn everything_added_is_in_the_file_when_it_finishes() {
        let path = fresh_path("all");
        let recorder = Recorder::start(&path).unwrap();
        recorder.add(Entry::Note("start".into())).unwrap();
        for i in 0..1_000 {
            recorder.add(Entry::Reading(PadRecord::at_rest(PadId(0), i))).unwrap();
        }
        recorder.finish().unwrap();
        let entries = crate::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(entries.len(), 1_001);
        assert_eq!(entries[1_000], Entry::Reading(PadRecord::at_rest(PadId(0), 999)));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn an_existing_file_is_never_overwritten() {
        let path = fresh_path("keep");
        std::fs::write(&path, "precious").unwrap();
        assert!(Recorder::start(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "precious");
        std::fs::remove_file(path).unwrap();
    }
}
