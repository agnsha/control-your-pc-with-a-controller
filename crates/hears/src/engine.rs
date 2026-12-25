//! whisper.cpp, through the few lines in `c/shim.c`.

#![allow(unsafe_code)] // Calling C.

use model::tuning::hearing as tune;
use std::ffi::{CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::NonNull;
use std::sync::atomic::AtomicBool;
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformation, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
};

unsafe extern "C" {
    fn hears_load(path: *const c_char) -> *mut c_void;
    fn hears_run(
        context: *mut c_void,
        samples: *const f32,
        count: c_int,
        threads: c_int,
        audio_ctx: c_int,
        hint: *const c_char,
        stop: *mut c_void,
        out: *mut c_char,
        room: c_int,
    ) -> c_int;
    fn hears_free(context: *mut c_void);
}

/// Room for what a minute of talking gives, several times over.
const ROOM: usize = 16 * 1024;

/// The model in memory.
pub struct Model(NonNull<c_void>);

impl Model {
    /// Reads the model file. `None` when it can't be read.
    #[must_use]
    pub fn load(file: &Path) -> Option<Self> {
        // whisper.cpp takes UTF-8 and turns it into Windows' own letters.
        let path = CString::new(file.to_str()?).ok()?;
        // SAFETY: a string that lives through the call.
        NonNull::new(unsafe { hears_load(path.as_ptr()) }).map(Self)
    }

    /// Writes down 16 kHz mono audio. `hint` holds words such as names that
    /// may be said. Ends early, with `None`, once `stop` is true.
    pub fn write_down(&mut self, samples: &[f32], hint: &str, stop: &AtomicBool) -> Option<String> {
        let hint = CString::new(hint.replace('\0', "")).ok()?;
        // The model wants a second at least.
        let mut padded = samples.to_vec();
        padded.resize(padded.len().max(crate::mic::RATE as usize * 11 / 10), 0.0);
        let mut out = vec![0_u8; ROOM];
        // 50 pieces to a second; all of them for long recordings.
        let pieces =
            (samples.len() * 50 / crate::mic::RATE as usize + tune::SPARE_PIECES).max(tune::LEAST_PIECES);
        let pieces = if pieces < 1500 { pieces } else { 0 };
        // SAFETY: the context is alive and only used here; the lengths are
        // those of the slices; `stop` outlives the call and C only reads it,
        // byte by byte.
        let used = unsafe {
            hears_run(
                self.0.as_ptr(),
                padded.as_ptr(),
                c_int::try_from(padded.len()).ok()?,
                c_int::try_from(threads()).ok()?,
                c_int::try_from(pieces).ok()?,
                hint.as_ptr(),
                stop.as_ptr().cast(),
                out.as_mut_ptr().cast(),
                ROOM as c_int,
            )
        };
        // Thrown away in the middle, it answers with nothing or with half.
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        out.truncate(usize::try_from(used).ok()?);
        Some(String::from_utf8_lossy(&out).into_owned())
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        // SAFETY: made by `hears_load`, and freed once.
        unsafe { hears_free(self.0.as_ptr()) };
    }
}

/// Two processor cores stay free for the rest of the PC.
fn threads() -> usize {
    cores().saturating_sub(tune::SPARE_CORES).clamp(1, tune::MOST_THREADS)
}

/// Physical cores.
fn cores() -> usize {
    let mut all = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); 512];
    let mut bytes = size_of_val(all.as_slice()) as u32;
    // SAFETY: the room is as large as is said.
    let answered = unsafe { GetLogicalProcessorInformation(Some(all.as_mut_ptr()), &raw mut bytes) };
    let filled = bytes as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
    let cores = all.iter().take(filled).filter(|p| p.Relationship == RelationProcessorCore).count();
    if answered.is_ok() && cores > 0 {
        cores
    } else {
        // Most likely two threads to a core.
        std::thread::available_parallelism().map_or(1, |n| n.get() / 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Needs the model and a WAV file (16 kHz mono, 16 bit), named by
    /// `VOICE_MODEL` and `VOICE_WAV`. Run it in a release build.
    #[test]
    #[ignore = "needs the 190 MB model"]
    fn a_spoken_sentence_is_written_down() {
        let of = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap());
        let wav = std::fs::read(of("VOICE_WAV")).unwrap();
        let at = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let samples: Vec<f32> = wav[at..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| f32::from(i16::from_le_bytes(*b)) / 32_768.0)
            .collect();
        let began = Instant::now();
        let mut model = Model::load(&of("VOICE_MODEL")).unwrap();
        println!("loaded in {:.2} s", began.elapsed().as_secs_f32());
        let loudness = crate::loudness(&samples);
        println!("loudest tenth of a second: {loudness:.3}");
        let hint = std::env::var("VOICE_HINT").unwrap_or_default();
        for _ in 0..2 {
            let began = Instant::now();
            let heard = model.write_down(&samples, &hint, &AtomicBool::new(false)).unwrap();
            println!(
                "{:.1} s of audio, {} threads, {:.2} s: {heard}",
                samples.len() as f32 / 16_000.0,
                threads(),
                began.elapsed().as_secs_f32()
            );
        }
        let began = Instant::now();
        assert_eq!(model.write_down(&samples, "", &AtomicBool::new(true)), None);
        println!("thrown away after {:.2} s", began.elapsed().as_secs_f32());
    }
}
