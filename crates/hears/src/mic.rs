//! The microphone, through Windows' oldest way, which turns whatever it
//! records into 16 kHz mono by itself.

#![allow(unsafe_code)] // Talking to Windows.

use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, waveInAddBuffer,
    waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader,
};
use windows::core::PSTR;

/// Samples a second, which is what the model takes.
pub(crate) const RATE: u32 = 16_000;

/// A recording that is going on. Dropping it closes the microphone.
pub(crate) struct Recording {
    device: HWAVEIN,
    /// Windows writes into these two until the device is reset.
    header: Box<WAVEHDR>,
    samples: Vec<i16>,
}

const HEADER: u32 = size_of::<WAVEHDR>() as u32;

impl Recording {
    /// Starts, with room for this many seconds. `None` when there is no
    /// microphone that can be opened.
    pub(crate) fn start(seconds: u64) -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device = HWAVEIN::default();
        // SAFETY: the format lives through the call, and the answer goes to a
        // local.
        let opened = unsafe {
            waveInOpen(Some(&raw mut device), WAVE_MAPPER, &raw const format, None, None, CALLBACK_NULL)
        };
        if opened != 0 {
            return None;
        }
        let mut samples = vec![0_i16; seconds as usize * RATE as usize];
        let header = Box::new(WAVEHDR {
            lpData: PSTR(samples.as_mut_ptr().cast()),
            dwBufferLength: (samples.len() * 2) as u32,
            ..WAVEHDR::default()
        });
        let mut recording = Self { device, header, samples };
        let header = &raw mut *recording.header;
        // SAFETY: the header and its samples stay where they are until `drop`
        // has taken them back.
        let fine = unsafe {
            waveInPrepareHeader(device, header, HEADER) == 0
                && waveInAddBuffer(device, header, HEADER) == 0
                && waveInStart(device) == 0
        };
        fine.then_some(recording)
    }

    /// Stops and answers what was heard, from -1 to 1.
    pub(crate) fn end(self) -> Vec<f32> {
        // SAFETY: the device is open. After this Windows writes no more.
        unsafe { waveInReset(self.device) };
        let recorded = (self.header.dwBytesRecorded / 2) as usize;
        self.samples.iter().take(recorded).map(|s| f32::from(*s) / 32_768.0).collect()
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        // SAFETY: the device is open and the header is the one that was
        // prepared. Resetting twice does no harm.
        unsafe {
            waveInReset(self.device);
            waveInUnprepareHeader(self.device, &raw mut *self.header, HEADER);
            waveInClose(self.device);
        }
    }
}
