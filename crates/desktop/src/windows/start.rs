use super::{registry, wide};
use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError, HANDLE};
use windows::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MessageBoxW, SPI_GETCLIENTAREAANIMATION, SW_SHOWNORMAL,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{PCWSTR, w};

/// Asks Windows for real pixels everywhere, also on enlarged screens. Must
/// come before anything else that has to do with the screen.
pub fn see_real_pixels() {
    // SAFETY: a plain call with a constant.
    if unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_err() {
        // Windows before 10. The app does not support it, but still runs.
    }
}

/// Shows one message and waits until it is closed.
pub fn say(title: &str, text: &str) {
    let (title, text) = (wide(title), wide(text));
    // SAFETY: both texts end with a zero and live through the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        )
    };
}

/// Opens a text file or folder of this app with whatever the PC uses for it.
pub fn open_file(path: &std::path::Path) {
    let path = wide(&path.to_string_lossy());
    // SAFETY: the path ends with a zero and lives through the call. Windows
    // itself tells the person when nothing can open it.
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(path.as_ptr()), None, None, SW_SHOWNORMAL) };
}

/// A page of Windows' own settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    /// Connecting a controller.
    Bluetooth,
    /// Recognizing speech over the internet.
    Speech,
    /// Which programs may use the microphone.
    Microphone,
}

/// Opens one of them.
pub fn open_settings(page: SettingsPage) {
    let address = match page {
        SettingsPage::Bluetooth => w!("ms-settings:bluetooth"),
        SettingsPage::Speech => w!("ms-settings:privacy-speech"),
        SettingsPage::Microphone => w!("ms-settings:privacy-microphone"),
    };
    // SAFETY: constant names of pages inside Windows.
    unsafe { ShellExecuteW(None, w!("open"), address, None, None, SW_SHOWNORMAL) };
}

/// How Windows is set to look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taste {
    /// Programs should be dark.
    pub dark: bool,
    /// Things should not move about.
    pub calm: bool,
}

/// Asks Windows for it.
#[must_use]
pub fn taste() -> Taste {
    const LOOKS: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let light = registry::number(registry::Of::Person, LOOKS, "AppsUseLightTheme");
    let mut moves = windows::core::BOOL::from(true);
    // SAFETY: the answer goes to a local of the size that this question has.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut moves).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    Taste { dark: light == Some(0), calm: asked.is_ok() && !moves.as_bool() }
}

/// Which day it is where the PC is, counted since 1970.
#[must_use]
pub fn today() -> u32 {
    const A_DAY: u64 = 24 * 60 * 60 * 10_000_000;
    // Windows counts from the year 1601.
    const DAYS_BEFORE: u64 = 134_774;
    let mut there = FILETIME::default();
    // SAFETY: a plain question, and an answer that goes to a local.
    let known = unsafe {
        let now = GetSystemTimeAsFileTime();
        FileTimeToLocalFileTime(&raw const now, &raw mut there)
    };
    if known.is_err() {
        return 0;
    }
    let since = (u64::from(there.dwHighDateTime) << 32) | u64::from(there.dwLowDateTime);
    u32::try_from((since / A_DAY).saturating_sub(DAYS_BEFORE)).unwrap_or_default()
}

/// The files of all programs that run now.
#[must_use]
pub fn running_programs() -> Vec<String> {
    let mut files = Vec::new();
    let mut entry =
        PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..PROCESSENTRY32W::default() };
    // SAFETY: `entry` has its size set, and the list is closed once.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return files };
        let mut more = Process32FirstW(list, &raw mut entry);
        while more.is_ok() {
            let name = entry.szExeFile.split(|unit| *unit == 0).next().unwrap_or_default();
            files.push(String::from_utf16_lossy(name));
            more = Process32NextW(list, &raw mut entry);
        }
        if CloseHandle(list).is_err() {
            // It closes with the program.
        }
    }
    files
}

/// The person's Documents folder, which is often moved into OneDrive.
#[must_use]
pub fn documents() -> Option<PathBuf> {
    // SAFETY: Windows gives a text that ends with a zero and that we must
    // free, once, after copying it.
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok()?;
        let copy = path.to_string().ok();
        CoTaskMemFree(Some(path.as_ptr().cast()));
        copy.map(PathBuf::from)
    }
}

/// Two copies would both press every key, so there may be only one.
#[derive(Debug)]
pub struct OnlyOne(HANDLE);

/// The app is running already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlreadyRunning;

impl OnlyOne {
    /// Claims the place. It is free again when this is dropped.
    ///
    /// # Errors
    /// If another copy has it.
    pub fn claim(name: &str) -> Result<Self, AlreadyRunning> {
        let name = wide(name);
        // SAFETY: the name ends with a zero and lives through the call. The
        // last error is read before anything else can change it.
        unsafe {
            match CreateMutexW(None, true, PCWSTR(name.as_ptr())) {
                Ok(claim) if GetLastError() != ERROR_ALREADY_EXISTS => Ok(Self(claim)),
                Ok(taken) => {
                    drop(Self(taken));
                    Err(AlreadyRunning)
                }
                Err(_) => Err(AlreadyRunning),
            }
        }
    }
}

impl Drop for OnlyOne {
    fn drop(&mut self) {
        // SAFETY: the handle came from `CreateMutexW` and is closed once.
        if unsafe { CloseHandle(self.0) }.is_err() {
            // Windows closes it with the program.
        }
    }
}
