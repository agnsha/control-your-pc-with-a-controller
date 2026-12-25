//! Reads aloud, with the voices that come with Windows and without the
//! internet: the selected text, or with none what is under the pointer.
//!
//! UI Automation tells the text, so the clipboard is left alone. What stands
//! in a password field is never read.

use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Foundation::POINT;
use windows::Win32::Media::Speech::{
    ISpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK, SPRS_IS_SPEAKING, SPVOICESTATUS, SpVoice,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationValuePattern,
    TextUnit_Paragraph, UIA_TextPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::{PWSTR, Result};

/// Letters that are read at most: a long article, not a whole book.
const MOST: usize = 20_000;

const NOTHING: &str = "There is nothing to read here.";
const PASSWORD: &str = "That is a password. It is not read.";
const NO_VOICE: &str = "Windows has no voice to read with.";

/// Reading happens on a thread of its own, because a program that does not
/// answer can take seconds. It ends when this is dropped.
pub struct Reader(Sender<()>);

impl Reader {
    /// `say` is told when there is nothing that could be read.
    ///
    /// # Errors
    /// If there is no thread.
    pub fn start(say: impl Fn(&'static str) + Send + 'static) -> std::io::Result<Self> {
        let (ask, asked) = channel();
        std::thread::Builder::new().name("reads".into()).spawn(move || read(&asked, &say))?;
        Ok(Self(ask))
    }

    /// Starts reading, or stops it.
    pub fn toggle(&self) {
        if self.0.send(()).is_err() {
            // Only after a crash, which has its own report.
        }
    }
}

fn read(asked: &Receiver<()>, say: &dyn Fn(&'static str)) {
    // SAFETY: once, at the start of this thread.
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    let mut voice: Option<ISpVoice> = None;
    while asked.recv().is_ok() {
        if voice.is_none() {
            // SAFETY: COM is ready on this thread.
            voice = unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_ALL) }.ok();
        }
        let Some(voice) = &voice else {
            say(NO_VOICE);
            continue;
        };
        if speaks(voice) {
            // SAFETY: an empty string that lives for good.
            let stopped = unsafe { voice.Speak(windows::core::w!(""), SPF_PURGEBEFORESPEAK.0 as u32, None) };
            if stopped.is_ok() {
                continue;
            }
        }
        let text = match wanted() {
            Ok(Ok(text)) => text,
            Ok(Err(why)) => {
                say(why);
                continue;
            }
            Err(_) => {
                say(NOTHING);
                continue;
            }
        };
        let text = super::wide(&text);
        let how = (SPF_ASYNC.0 | SPF_IS_NOT_XML.0 | SPF_PURGEBEFORESPEAK.0) as u32;
        // SAFETY: the string ends with a zero; the voice copies it before it
        // answers.
        if unsafe { voice.Speak(windows::core::PCWSTR(text.as_ptr()), how, None) }.is_err() {
            say(NO_VOICE);
        }
    }
}

fn speaks(voice: &ISpVoice) -> bool {
    let mut status = SPVOICESTATUS::default();
    let mut bookmark = PWSTR::null();
    // SAFETY: both are written to; the bookmark is Windows' memory, given back
    // here.
    unsafe {
        let told = voice.GetStatus(&mut status, &mut bookmark);
        CoTaskMemFree(Some(bookmark.0.cast_const().cast()));
        told.is_ok() && status.dwRunningState == SPRS_IS_SPEAKING.0 as u32
    }
}

/// The text to read, or why there is none.
fn wanted() -> Result<std::result::Result<String, &'static str>> {
    // SAFETY: COM is ready on this thread. Everything UI Automation returns
    // is owned by the values that hold it.
    unsafe {
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        // What is selected, where the typing goes.
        if let Ok(focused) = automation.GetFocusedElement()
            && !focused.CurrentIsPassword()?.as_bool()
            && let Some(text) = selected(&focused).filter(|text| !text.trim().is_empty())
        {
            return Ok(Ok(text));
        }
        let mut at = POINT::default();
        GetCursorPos(&mut at)?;
        let under = automation.ElementFromPoint(at)?;
        if under.CurrentIsPassword()?.as_bool() {
            return Ok(Err(PASSWORD));
        }
        let text = [paragraph(&under, at), Some(under.CurrentName()?.to_string()), value(&under)]
            .into_iter()
            .flatten()
            .find(|text| !text.trim().is_empty());
        Ok(text.ok_or(NOTHING))
    }
}

fn text_pattern(element: &IUIAutomationElement) -> Option<IUIAutomationTextPattern> {
    // SAFETY: the element is alive.
    unsafe { element.GetCurrentPatternAs(UIA_TextPatternId) }.ok()
}

fn selected(element: &IUIAutomationElement) -> Option<String> {
    // SAFETY: the pattern and its ranges are alive while they are held.
    unsafe {
        let ranges = text_pattern(element)?.GetSelection().ok()?;
        let mut all = String::new();
        for i in 0..ranges.Length().ok()? {
            all.push_str(&ranges.GetElement(i).ok()?.GetText(MOST as i32).ok()?.to_string());
            if all.len() >= MOST {
                break;
            }
        }
        Some(all)
    }
}

/// The paragraph under the pointer, in text such as a page or a document.
fn paragraph(element: &IUIAutomationElement, at: POINT) -> Option<String> {
    // SAFETY: as above.
    unsafe {
        let range = text_pattern(element)?.RangeFromPoint(at).ok()?;
        range.ExpandToEnclosingUnit(TextUnit_Paragraph).ok()?;
        Some(range.GetText(MOST as i32).ok()?.to_string())
    }
}

fn value(element: &IUIAutomationElement) -> Option<String> {
    // SAFETY: as above.
    unsafe {
        let pattern: IUIAutomationValuePattern = element.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
        Some(pattern.CurrentValue().ok()?.to_string().chars().take(MOST).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a real desktop. Silent, and shows no text, only how much.
    #[test]
    #[ignore = "looks at what is really on the screen"]
    fn it_finds_text_and_the_voice_starts_and_stops() {
        // SAFETY: once, at the start of this thread; COM is ready after it.
        let voice: ISpVoice = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            CoCreateInstance(&SpVoice, None, CLSCTX_ALL).unwrap()
        };
        println!("{:?}", wanted().map(|found| found.map(|text| text.chars().count())));
        assert!(!speaks(&voice));
        let text = windows::core::w!("One two three four five six seven eight nine ten.");
        // SAFETY: both strings live for good.
        unsafe {
            voice.SetVolume(0).unwrap();
            voice.Speak(text, (SPF_ASYNC.0 | SPF_IS_NOT_XML.0) as u32, None).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(500));
            assert!(speaks(&voice));
            voice.Speak(windows::core::w!(""), SPF_PURGEBEFORESPEAK.0 as u32, None).unwrap();
        }
        assert!(!speaks(&voice));
    }
}
