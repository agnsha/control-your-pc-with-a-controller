//! Finds out whether Windows can hear the person, and whether it does now.
//!
//! Windows says nothing about its voice typing to other programs. But it
//! notes which program uses the microphone, for its own privacy page, and
//! there everybody can read it.

use super::registry::{Of, below, number, text};
use crate::voice::{Missing, missing};
use windows::Win32::Media::Audio::waveInGetNumDevs;

const USERS: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const ONLINE: &str = r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy";

/// Why voice typing can't work on this PC, as far as Windows tells.
#[must_use]
pub fn speech_misses() -> Option<Missing> {
    // SAFETY: a plain question.
    let microphones = unsafe { waveInGetNumDevs() };
    let allowed = |of| text(of, USERS, "Value").is_none_or(|v| !v.eq_ignore_ascii_case("deny"));
    missing(
        text(Of::Pc, VERSION, "CurrentBuildNumber").and_then(|v| v.parse().ok()),
        microphones,
        allowed(Of::Pc) && allowed(Of::Person),
        number(Of::Person, ONLINE, "HasAccepted").map(|v| v != 0),
    )
}

/// Parts of Windows that use the microphone at this moment. `None` when
/// Windows does not tell.
#[must_use]
pub fn who_listens() -> Option<Vec<String>> {
    let all = below(Of::Person, USERS)?;
    Some(
        all.into_iter()
            // Ordinary programs are in a place of their own below this. Voice
            // typing belongs to Windows.
            .filter(|name| name != "NonPackaged")
            .filter(|name| number(Of::Person, &format!(r"{USERS}\{name}"), "LastUsedTimeStop") == Some(0))
            .collect(),
    )
}
