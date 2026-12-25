//! The one thing that is ever fetched from the internet: the model, when the
//! person asks for it. Windows' own curl does it.

#![allow(unsafe_code)] // Asking Windows for its folder and its SHA-256.

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
    BCryptHashData,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;

/// Where it comes from: whisper.cpp's own models (MIT), at one fixed state.
const ADDRESS: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin";
/// What Hugging Face publishes for this file.
const SHA256: &str = "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb";
const SIZE: u64 = 190_085_487;
/// No window of its own for curl.
const NO_WINDOW: u32 = 0x0800_0000;

/// Where the model belongs, and whether it is there.
#[must_use]
pub fn model_file() -> Option<(PathBuf, bool)> {
    let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Controller app");
    let file = folder.join("ggml-small-q5_1.bin");
    // The sum was checked before it got this name.
    let there = fs::metadata(&file).is_ok_and(|m| m.len() == SIZE);
    Some((file, there))
}

/// How a download is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Percent that has arrived.
    Running(u8),
    /// The file is there and is the right one.
    Done,
    /// It did not work, and why.
    Failed(&'static str),
}

/// A download on a thread of its own. Dropping it stops it.
pub struct Download {
    target: PathBuf,
    stop: Arc<AtomicBool>,
    arrived: Arc<AtomicU64>,
    thread: Option<JoinHandle<Result<(), &'static str>>>,
}

impl Download {
    /// Starts fetching the model to `target`.
    ///
    /// # Errors
    /// If there is no thread.
    pub fn start(target: PathBuf) -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let arrived = Arc::new(AtomicU64::new(0));
        let thread = std::thread::Builder::new().name("download".into()).spawn({
            let (target, stop, arrived) = (target.clone(), Arc::clone(&stop), Arc::clone(&arrived));
            move || {
                // Beside it, so that a half file never has the real name.
                let part = target.with_extension("part");
                let got = fetch(&part, &stop, &arrived)
                    .and_then(|()| check(&part))
                    .and_then(|()| fs::rename(&part, &target).map_err(|_| "The file could not be saved."));
                if got.is_err() && fs::remove_file(&part).is_err() {
                    // Nothing of it was written.
                }
                got
            }
        })?;
        Ok(Self { target, stop, arrived, thread: Some(thread) })
    }

    /// How far it is. `Done` and `Failed` are answered once.
    pub fn progress(&mut self) -> Progress {
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            return match self.thread.take().map(JoinHandle::join) {
                Some(Ok(Ok(()))) if self.target.is_file() => Progress::Done,
                Some(Ok(Err(why))) => Progress::Failed(why),
                _ => Progress::Failed("The download stopped."),
            };
        }
        Progress::Running((self.arrived.load(Ordering::Relaxed) * 100 / SIZE).min(100) as u8)
    }
}

impl Drop for Download {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            // The crash report has been written already.
        }
    }
}

fn fetch(part: &Path, stop: &AtomicBool, arrived: &AtomicU64) -> Result<(), &'static str> {
    const NOT_SAVED: &str = "The file could not be saved.";
    if let Some(folder) = part.parent() {
        fs::create_dir_all(folder).map_err(|_| NOT_SAVED)?;
    }
    // By its full path, so that no other program of the same name runs.
    let mut curl = Command::new(curl().ok_or("Windows' curl was not found.")?)
        // Only https, and give up after a minute of nearly nothing.
        .args(["-q", "-sfL", "--proto", "=https", "--connect-timeout", "30"])
        .args(["--speed-limit", "1000", "--speed-time", "60", "-o"])
        .arg(part)
        .arg(ADDRESS)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|_| "Windows' curl could not be started.")?;
    loop {
        match curl.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) | Err(_) => return Err("The download failed. Check the internet connection."),
            Ok(None) if stop.load(Ordering::Relaxed) => {
                if curl.kill().is_err() || curl.wait().is_err() {
                    // It has ended by itself.
                }
                return Err("The download was stopped.");
            }
            Ok(None) => {}
        }
        arrived.store(fs::metadata(part).map_or(0, |m| m.len()), Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn curl() -> Option<PathBuf> {
    let mut name = [0_u16; 260];
    // SAFETY: the room is as large as is said.
    let length = unsafe { GetSystemDirectoryW(Some(&mut name)) } as usize;
    let folder = String::from_utf16(name.get(..length).filter(|n| !n.is_empty())?).ok()?;
    Some(PathBuf::from(folder).join("curl.exe"))
}

fn check(part: &Path) -> Result<(), &'static str> {
    let same = File::open(part).and_then(sha256).is_ok_and(|sum| sum == SHA256);
    if same { Ok(()) } else { Err("The file that arrived is not the right one.") }
}

fn sha256(mut from: impl Read) -> io::Result<String> {
    let ok = |status: windows::Win32::Foundation::NTSTATUS| status.ok().map_err(io::Error::other);
    let mut hash = BCRYPT_HASH_HANDLE::default();
    // SAFETY: the answer goes to a local; Windows keeps its own room.
    ok(unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &raw mut hash, None, None, 0) })?;
    let mut piece = vec![0_u8; 1 << 16];
    let mut sum = [0_u8; 32];
    let summed = loop {
        match from.read(&mut piece) {
            // SAFETY: the hash is open, and the room is 32 bytes as SHA-256
            // needs.
            Ok(0) => break ok(unsafe { BCryptFinishHash(hash, &mut sum, 0) }),
            Ok(read) => {
                // SAFETY: the hash is open; the slice is what was read.
                let taken = ok(unsafe { BCryptHashData(hash, piece.get(..read).unwrap_or_default(), 0) });
                if taken.is_err() {
                    break taken;
                }
            }
            Err(e) => break Err(e),
        }
    };
    // SAFETY: opened above, closed once.
    let closed = ok(unsafe { BCryptDestroyHash(hash) });
    summed.and(closed)?;
    Ok(sum.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_sums_as_everyone_does() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(&b"abc"[..]).ok().as_deref(), Some(abc));
    }

    #[test]
    fn a_wrong_file_is_refused() {
        let file = std::env::temp_dir().join(format!("hears-{}.part", std::process::id()));
        fs::write(&file, "half a model").unwrap();
        assert!(check(&file).is_err());
        fs::remove_file(&file).unwrap();
    }
}
