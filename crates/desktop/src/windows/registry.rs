//! Small questions to the registry, and the one thing the app writes there.

use super::wide;
use std::path::Path;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_DWORD,
    RRF_RT_REG_QWORD, RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegEnumKeyExW, RegGetValueW,
    RegOpenKeyExW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, PWSTR, Result};

/// Whose settings.
#[derive(Clone, Copy, Debug)]
pub(super) enum Of {
    Person,
    Pc,
}

impl Of {
    const fn root(self) -> HKEY {
        match self {
            Self::Person => HKEY_CURRENT_USER,
            Self::Pc => HKEY_LOCAL_MACHINE,
        }
    }
}

pub(super) fn text(of: Of, key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut found = [0_u16; 512];
    let mut bytes = size_of_val(&found) as u32;
    // SAFETY: names end with a zero; the answer goes to a local whose size is
    // passed along and set to what was written, its zero included.
    let answer = unsafe {
        RegGetValueW(
            of.root(),
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(found.as_mut_ptr().cast()),
            Some(&raw mut bytes),
        )
    };
    let letters = (bytes as usize / 2).saturating_sub(1);
    (answer == ERROR_SUCCESS).then(|| String::from_utf16_lossy(found.get(..letters).unwrap_or_default()))
}

/// A number of four or eight bytes.
pub(super) fn number(of: Of, key: &str, name: &str) -> Option<u64> {
    let (key, name) = (wide(key), wide(name));
    let mut found = 0_u64;
    let mut bytes = size_of::<u64>() as u32;
    // SAFETY: as above. The PC stores the low bytes first, so four bytes fill
    // the low half of a zero.
    let answer = unsafe {
        RegGetValueW(
            of.root(),
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD | RRF_RT_REG_QWORD,
            None,
            Some((&raw mut found).cast()),
            Some(&raw mut bytes),
        )
    };
    (answer == ERROR_SUCCESS).then_some(found)
}

/// Names of what is below a key. `None` when the key is not there.
pub(super) fn below(of: Of, key: &str) -> Option<Vec<String>> {
    let key = wide(key);
    let mut open = HKEY::default();
    let mut names = Vec::new();
    // SAFETY: the key is closed once after its last use; every name goes to a
    // local whose size is passed along.
    unsafe {
        let answer = RegOpenKeyExW(of.root(), PCWSTR(key.as_ptr()), None, KEY_READ, &raw mut open);
        if answer != ERROR_SUCCESS {
            return None;
        }
        for i in 0..1_000 {
            let mut name = [0_u16; 256];
            let mut length = name.len() as u32;
            let to = Some(PWSTR(name.as_mut_ptr()));
            if RegEnumKeyExW(open, i, to, &raw mut length, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            names.push(String::from_utf16_lossy(name.get(..length as usize).unwrap_or_default()));
        }
        if RegCloseKey(open) != ERROR_SUCCESS {
            // It closes with the program.
        }
    }
    Some(names)
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "Controller app";

/// Does the app start with Windows?
#[must_use]
pub fn starts_with_windows() -> bool {
    text(Of::Person, RUN, NAME).is_some()
}

/// Starts this program with Windows from now on, or no longer. `words` come
/// after its name.
///
/// # Errors
/// If Windows refuses.
pub fn start_with_windows(program: Option<&Path>, words: &str) -> Result<()> {
    let (key, name) = (wide(RUN), wide(NAME));
    let Some(program) = program else {
        // SAFETY: both names end with a zero and live through the call.
        let gone =
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr())) };
        return if starts_with_windows() { gone.ok() } else { Ok(()) };
    };
    let line = wide(&format!("\"{}\" {words}", program.display()));
    let kind: REG_VALUE_TYPE = REG_SZ;
    // SAFETY: as above, and the length given is that of the line in bytes.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            kind.0,
            Some(line.as_ptr().cast()),
            size_of_val(line.as_slice()) as u32,
        )
    }
    .ok()
}
