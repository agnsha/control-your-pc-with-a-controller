//! Finds the buttons of a real window. Runs on Windows only.
//!
//! The window belongs to a second copy of this test, because the finder
//! leaves out windows of its own process.
#![cfg(windows)]
#![allow(unsafe_code, non_upper_case_globals, clippy::unwrap_used)] // Windows' own names.

use model::{Area, TargetKind};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use targets::{Look, WindowsLook};
use windows::Win32::Foundation::{E_NOTIMPL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, SAFEARRAY};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{IUnknown, Result, implement, w};

const SHOW: &str = "SHOW_A_WINDOW";

/// Ends the other process, also when the test fails.
struct Other(Child);

impl Drop for Other {
    fn drop(&mut self) {
        self.0.kill().and_then(|()| self.0.wait()).map(drop).unwrap();
    }
}

#[test]
fn only_things_that_can_be_used_are_found_and_where_they_are() {
    // As the app does. Otherwise an enlarged screen has two sets of places.
    // SAFETY: a plain call before any window is made.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.unwrap();
    if std::env::var_os(SHOW).is_some() {
        show_a_window();
        return;
    }
    let other = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "only_things_that_can_be_used_are_found_and_where_they_are"])
        .env(SHOW, "1")
        .stdout(Stdio::null())
        .spawn()
        .map(Other)
        .unwrap();
    let mut eyes = WindowsLook::new(std::sync::Arc::default()).unwrap();
    let screen = Area::new(0.0, 0.0, 1024.0, 768.0);
    let began = Instant::now();
    let mut seen = Vec::new();
    while began.elapsed() < Duration::from_secs(10)
        && !seen.iter().any(|t: &model::Target| t.kind == TargetKind::Text)
    {
        std::thread::sleep(Duration::from_millis(200));
        let look = Instant::now();
        seen = eyes.look(screen);
        println!("{} things in {:?}: {seen:?} {:?}", seen.len(), look.elapsed(), eyes.trouble());
    }
    drop(other);
    let mut found: Vec<(TargetKind, Area)> = seen.iter().map(|t| (t.kind, t.area)).collect();
    // Wine can't tell which buttons can't be used, so there one more shows.
    let on_wine = std::env::var_os("WINEPREFIX").is_some();
    // Only its own window counts: other windows and icons may be there too.
    let own = Area::new(100.0, 100.0, 700.0, if on_wine { 280.0 } else { 400.0 });
    found.retain(|(_, area)| {
        area.min.x >= own.min.x && area.min.y >= own.min.y && area.min.x < own.max.x && area.min.y < own.max.y
    });
    assert_eq!(
        found,
        [
            (TargetKind::Click, Area::new(120.0, 140.0, 240.0, 180.0)),
            (TargetKind::Text, Area::new(120.0, 200.0, 320.0, 230.0)),
        ]
    );
}

/// What the window says is in it: kind, left, top, width, height, usable, off the screen.
const THINGS: [(UIA_CONTROLTYPE_ID, f64, f64, f64, f64, bool, bool); 5] = [
    (UIA_ButtonControlTypeId, 120.0, 140.0, 120.0, 40.0, true, false),
    (UIA_EditControlTypeId, 120.0, 200.0, 200.0, 30.0, true, false),
    (UIA_TextControlTypeId, 120.0, 240.0, 200.0, 30.0, true, false),
    (UIA_ButtonControlTypeId, 120.0, 280.0, 120.0, 40.0, false, false),
    (UIA_ButtonControlTypeId, 120.0, 330.0, 120.0, 40.0, true, true),
];

/// Describes the window, or one thing in it, the way real programs do.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Describes {
    window: HWND,
    thing: Option<usize>,
}

impl Describes {
    fn part(&self, thing: Option<usize>) -> Result<IRawElementProviderFragment> {
        match thing {
            Some(i) if i >= THINGS.len() => Err(E_NOTIMPL.into()),
            thing => Ok(Self { window: self.window, thing }.into()),
        }
    }
}

impl IRawElementProviderSimple_Impl for Describes_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        Err(E_NOTIMPL.into())
    }
    fn GetPropertyValue(&self, what: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let Some((kind, _, _, _, _, usable, off)) = self.thing.map(|i| THINGS[i]) else {
            return Ok(VARIANT::default());
        };
        Ok(match what {
            UIA_ControlTypePropertyId => VARIANT::from(kind.0),
            UIA_IsEnabledPropertyId => VARIANT::from(usable),
            UIA_IsOffscreenPropertyId => VARIANT::from(off),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        if self.thing.is_some() {
            return Err(E_NOTIMPL.into());
        }
        // SAFETY: the window belongs to this thread.
        unsafe { UiaHostProviderFromHwnd(self.window) }
    }
}

impl IRawElementProviderFragment_Impl for Describes_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        match (self.thing, to) {
            (None, NavigateDirection_FirstChild) => self.part(Some(0)),
            (None, NavigateDirection_LastChild) => self.part(Some(THINGS.len() - 1)),
            (Some(_), NavigateDirection_Parent) => self.part(None),
            (Some(i), NavigateDirection_NextSibling) => self.part(Some(i + 1)),
            (Some(i), NavigateDirection_PreviousSibling) if i > 0 => self.part(Some(i - 1)),
            _ => Err(E_NOTIMPL.into()),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let i = self.thing.map_or(-1, |i| i as i32);
        // SAFETY: a new list of two numbers, given away to the caller.
        unsafe {
            let list = SafeArrayCreateVector(VT_I4, 0, 2);
            for (place, number) in [(0, UiaAppendRuntimeId as i32), (1, i)] {
                SafeArrayPutElement(list, &raw const place, (&raw const number).cast())?;
            }
            Ok(list)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(self.thing.map_or(UiaRect::default(), |i| {
            let (_, left, top, width, height, ..) = THINGS[i];
            UiaRect { left, top, width, height }
        }))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Describes { window: self.window, thing: None }.into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Describes_Impl {
    fn ElementProviderFromPoint(&self, _: f64, _: f64) -> Result<IRawElementProviderFragment> {
        Err(E_NOTIMPL.into())
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        Err(E_NOTIMPL.into())
    }
}

/// # Safety
/// Only for Windows to call.
unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: arguments are passed on as they came.
    unsafe {
        if message == WM_GETOBJECT && l.0 as i32 == UiaRootObjectId {
            let root: IRawElementProviderSimple = Describes { window, thing: None }.into();
            return UiaReturnRawElementProvider(window, w, l, &root);
        }
        DefWindowProcW(window, message, w, l)
    }
}

fn show_a_window() {
    // SAFETY: plain window calls on one thread with constant names.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
        let class =
            WNDCLASSW { lpfnWndProc: Some(answer), lpszClassName: w!("Things"), ..WNDCLASSW::default() };
        assert_ne!(RegisterClassW(&raw const class), 0);
        let style = WS_POPUP | WS_VISIBLE;
        // A new program may not put its window in front, so it would be covered.
        let place = WS_EX_TOPMOST;
        CreateWindowExW(place, w!("Things"), w!("Things"), style, 100, 100, 500, 300, None, None, None, None)
            .unwrap();
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&raw const message);
        }
    }
}
