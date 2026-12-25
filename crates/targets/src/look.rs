//! Asks Windows' UI Automation what is on the screen.
#![allow(unsafe_code, non_upper_case_globals)] // Windows' own names.

use crate::board::Look;
use crate::own::OwnWindow;
use crate::sort::{Found, Frame, tidy, worth_looking};
use model::tuning::looking as tune;
use model::{Area, Target, TargetKind};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_EX_TRANSPARENT,
};
use windows::core::{BOOL, Error, Interface, Result};

/// The link to UI Automation. It stays on the thread that made it.
#[derive(Debug)]
pub struct WindowsLook {
    automation: IUIAutomation,
    wanted: IUIAutomationCondition,
    details: IUIAutomationCacheRequest,
    own: Arc<OwnWindow>,
    trouble: Option<Error>,
}

/// Kinds of things that do something when clicked.
const CLICKED: [UIA_CONTROLTYPE_ID; 15] = [
    UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId,
    UIA_HyperlinkControlTypeId,
    UIA_ListItemControlTypeId,
    UIA_MenuItemControlTypeId,
    UIA_RadioButtonControlTypeId,
    UIA_SplitButtonControlTypeId,
    UIA_TabItemControlTypeId,
    UIA_TreeItemControlTypeId,
    UIA_DataItemControlTypeId,
    UIA_HeaderItemControlTypeId,
    UIA_SliderControlTypeId,
    UIA_SpinnerControlTypeId,
    UIA_ThumbControlTypeId,
];

impl WindowsLook {
    /// Connects to UI Automation. `own` tells about the app's own window.
    ///
    /// # Errors
    /// If this Windows has none, or it does not work.
    pub fn new(own: Arc<OwnWindow>) -> Result<Self> {
        // SAFETY: plain COM calls on objects that live as long as they are
        // used; this thread belongs to the finder alone.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))?;
            if let Ok(newer) = automation.cast::<IUIAutomation2>()
                && newer
                    .SetConnectionTimeout(tune::ANSWER_MS)
                    .and_then(|()| newer.SetTransactionTimeout(tune::ANSWER_MS))
                    .is_err()
            {
                // Then slow programs get the usual, longer time.
            }

            let is = |what, value: &VARIANT| automation.CreatePropertyCondition(what, value);
            let yes = VARIANT::from(true);
            let no = VARIANT::from(false);
            let on_screen = is(UIA_IsOffscreenPropertyId, &no)?;
            // Asking only for useful things keeps the answers short. Where
            // that can't be asked, `look_into` sorts out the rest.
            let useful = || {
                let mut any = vec![
                    Some(is(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0))?),
                    Some(is(UIA_IsScrollPatternAvailablePropertyId, &yes)?),
                    Some(is(UIA_IsInvokePatternAvailablePropertyId, &yes)?),
                ];
                for kind in CLICKED {
                    any.push(Some(is(UIA_ControlTypePropertyId, &VARIANT::from(kind.0))?));
                }
                let usable =
                    automation.CreateAndCondition(&on_screen, &is(UIA_IsEnabledPropertyId, &yes)?)?;
                automation.CreateAndCondition(&usable, &automation.CreateOrConditionFromNativeArray(&any)?)
            };
            let wanted = useful().unwrap_or_else(|_| on_screen.clone());

            let details = automation.CreateCacheRequest()?;
            details.AddProperty(UIA_BoundingRectanglePropertyId)?;
            details.AddProperty(UIA_ControlTypePropertyId)?;
            details.AddProperty(UIA_IsEnabledPropertyId)?;
            details.AddProperty(UIA_IsScrollPatternAvailablePropertyId)?;
            details.AddProperty(UIA_IsInvokePatternAvailablePropertyId)?;
            // Only these facts, and no link back to each thing, is far faster.
            if details.SetAutomationElementMode(AutomationElementMode_None).is_err() {
                // Slower, but it works.
            }
            Ok(Self { automation, wanted, details, own, trouble: None })
        }
    }

    /// What went wrong in the last look, for the notes.
    #[must_use]
    pub fn trouble(&self) -> Option<String> {
        self.trouble.as_ref().map(ToString::to_string)
    }

    fn look_into(&self, window: HWND, place: usize, found: &mut Vec<Found>) -> Result<()> {
        // SAFETY: COM calls on live objects; a window that has closed since
        // gives an error.
        unsafe {
            let top = self.automation.ElementFromHandle(window)?;
            let things = top.FindAllBuildCache(TreeScope_Descendants, &self.wanted, &self.details)?;
            for i in 0..things.Length()?.min(tune::MOST as i32) {
                let thing = things.GetElement(i)?;
                let area = to_area(thing.CachedBoundingRectangle()?);
                let kind = thing.CachedControlType()?;
                let has = |what| {
                    thing.GetCachedPropertyValue(what).and_then(|v| bool::try_from(&v)).unwrap_or(false)
                };
                // Mostly asked for already, so not knowing is no reason to
                // leave it out.
                if thing.CachedIsEnabled().is_ok_and(|yes| !yes.as_bool()) {
                    continue;
                }
                let kind = if kind == UIA_EditControlTypeId {
                    TargetKind::Text
                } else if CLICKED.contains(&kind) || has(UIA_IsInvokePatternAvailablePropertyId) {
                    TargetKind::Click
                } else if has(UIA_IsScrollPatternAvailablePropertyId) {
                    TargetKind::Scroll
                } else {
                    continue;
                };
                found.push(Found { window: place, area, kind });
            }
        }
        Ok(())
    }
}

impl Look for WindowsLook {
    fn look(&mut self, screen: Area) -> Vec<Target> {
        let began = Instant::now();
        self.trouble = None;
        let own = self.own.known();
        let windows = visible_windows(own.as_ref().map_or(0, |o| o.id));
        let mut found = Vec::new();
        for place in worth_looking(&windows, screen) {
            if began.elapsed() > Duration::from_millis(tune::LONGEST_MS) {
                break;
            }
            let Some(frame) = windows.get(place) else { continue };
            // It closed, hangs or describes nothing. The others still count.
            // Some have nothing to describe, and an empty answer is an error
            // here that says "success".
            if let Some(own) = own.as_ref().filter(|own| own.id == frame.id.0 as usize) {
                let things = own.things.iter();
                found.extend(things.map(|(area, kind)| Found { window: place, area: *area, kind: *kind }));
                continue;
            }
            if let Err(e) = self.look_into(frame.id, place, &mut found)
                && e.code().is_err()
            {
                self.trouble = Some(e);
            }
        }
        // SAFETY: a plain question.
        let front = unsafe { GetForegroundWindow() };
        let front = windows.iter().position(|w| w.id == front).unwrap_or(usize::MAX);
        tidy(&found, &windows, front, screen)
    }
}

/// Every window a person can see, from the front to the back.
/// Of this app's own windows only `own` counts.
fn visible_windows(own: usize) -> Vec<Frame<HWND>> {
    let mut list = (Vec::new(), own);
    // SAFETY: the callback gets back the pointer given here and runs only
    // during this call, while `list` is alive and not used elsewhere.
    let all = unsafe { EnumWindows(Some(add_window), LPARAM((&raw mut list) as isize)) };
    if all.is_err() {
        // Fewer windows are fine.
    }
    list.0
}

/// # Safety
/// Only for `EnumWindows`, with a pointer to a list of frames and a number.
unsafe extern "system" fn add_window(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `visible_windows` passes a pointer to its own list.
    let (frames, own) = unsafe { &mut *(list.0 as *mut (Vec<Frame<HWND>>, usize)) };
    if let Some(area) = seen_area(window, *own) {
        frames.push(Frame { id: window, area });
    }
    true.into()
}

/// Where a window is, or `None` when nobody can see or click it.
fn seen_area(window: HWND, own: usize) -> Option<Area> {
    // SAFETY: a window that has closed since makes these calls fail, which
    // is handled; every pointer is to a local of the size given.
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return None;
        }
        // Clicks go through it, as through this app's own keyboard.
        if GetWindowLongPtrW(window, GWL_EXSTYLE) & WS_EX_TRANSPARENT.0 as isize != 0 {
            return None;
        }
        let mut owner = 0;
        GetWindowThreadProcessId(window, Some(&raw mut owner));
        if owner == GetCurrentProcessId() && window.0 as usize != own {
            return None;
        }
        // Windows keeps closed Store apps and other desktops "visible".
        let mut cloaked = 0_u32;
        let asked =
            DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        if asked.is_ok() && cloaked != 0 {
            return None;
        }
        let mut area = RECT::default();
        let without_shadow = DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut area).cast(),
            size_of::<RECT>() as u32,
        );
        if without_shadow.is_err() {
            GetWindowRect(window, &raw mut area).ok()?;
        }
        (area.right > area.left && area.bottom > area.top).then(|| to_area(area))
    }
}

fn to_area(rect: RECT) -> Area {
    Area::new(rect.left as f32, rect.top as f32, rect.right as f32, rect.bottom as f32)
}
