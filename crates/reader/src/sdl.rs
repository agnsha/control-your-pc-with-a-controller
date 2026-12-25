//! The link to SDL3, and the only unsafe code for controllers.
#![allow(unsafe_code)]

use crate::collect::{Change, Collector, Side};
use model::tuning::{feeling, reading as tune};
use model::{Button, Feel, Link, PadAbilities, PadEvent, PadFamily, PadId, PadInfo, Vec2, Vec3};
use sdl3_sys::everything::*;
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char};
use std::marker::PhantomData;

const STANDARD_GRAVITY: f32 = 9.806_65;

/// Controllers cannot be read at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderError(String);

impl std::fmt::Display for ReaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "controllers can't be read: {}", self.0)
    }
}
impl std::error::Error for ReaderError {}

/// Reads every connected controller.
///
/// It must stay on the thread that opened it, which the compiler enforces.
#[derive(Debug)]
pub struct Reader {
    open: BTreeMap<PadId, *mut SDL_Gamepad>,
    collector: Collector,
    _stays_on_its_thread: PhantomData<*mut ()>,
}

impl Reader {
    /// Starts looking for controllers.
    ///
    /// # Errors
    /// If the controller library cannot start.
    pub fn open() -> Result<Self, ReaderError> {
        let hints = [
            // Keep reading while another window is in front.
            (SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1"),
            // Without this a DualShock 4 on Bluetooth hides its gyro.
            (SDL_HINT_JOYSTICK_ENHANCED_REPORTS, c"1"),
            // Xbox pads need a message loop, and this thread has none.
            (SDL_HINT_JOYSTICK_THREAD, c"1"),
            (SDL_HINT_NO_SIGNAL_HANDLERS, c"1"),
        ];
        // SAFETY: plain calls with constant, nul-terminated strings, before
        // anything else in the process uses SDL.
        let started = unsafe {
            SDL_SetMainReady();
            for (name, value) in hints {
                // A refused hint only means SDL keeps its default.
                SDL_SetHint(name, value.as_ptr());
            }
            SDL_InitSubSystem(SDL_INIT_GAMEPAD)
        };
        if !started {
            return Err(ReaderError(last_error()));
        }
        Ok(Self { open: BTreeMap::new(), collector: Collector::default(), _stays_on_its_thread: PhantomData })
    }

    /// The time readings are stamped with, in microseconds.
    #[must_use]
    pub fn now_us(&self) -> u64 {
        // SAFETY: always callable.
        unsafe { SDL_GetTicksNS() / 1_000 }
    }

    /// Waits a moment for news and adds it to `out`.
    pub fn wait(&mut self, out: &mut Vec<PadEvent>) {
        let mut event = SDL_Event::default();
        // SAFETY: `event` is valid for writing for the whole call.
        let mut found = unsafe { SDL_WaitEventTimeout(&raw mut event, tune::WAIT_MS) };
        while found {
            self.take_in(&event, out);
            // SAFETY: as above.
            found = unsafe { SDL_PollEvent(&raw mut event) };
        }
        self.collector.tick(self.now_us(), out);
    }

    /// Lets the person feel or see something on this controller. Does nothing
    /// when it can't, as with a pad that has no light.
    pub fn feel(&self, id: PadId, feel: Feel) {
        let Some(pad) = self.open.get(&id) else { return };
        // SAFETY: every pad in the list is open. The answer only says whether
        // the pad has motors or a light.
        unsafe {
            match feel {
                Feel::Tick => SDL_RumbleGamepad(*pad, 0, feeling::TICK_FAST, feeling::TICK_MS),
                Feel::Buzz => {
                    SDL_RumbleGamepad(*pad, feeling::BUZZ_SLOW, feeling::BUZZ_FAST, feeling::BUZZ_MS)
                }
                Feel::Light(red, green, blue) => SDL_SetGamepadLED(*pad, red, green, blue),
            }
        };
    }

    fn take_in(&mut self, event: &SDL_Event, out: &mut Vec<PadEvent>) {
        // SAFETY: every variant starts with its type, and SDL fills in the
        // variant that belongs to the type; each arm reads only that one.
        unsafe {
            let us = |ns: u64| ns / 1_000;
            match SDL_EventType(event.r#type) {
                SDL_EVENT_GAMEPAD_ADDED => {
                    self.connect(event.gdevice.which, out);
                }
                SDL_EVENT_GAMEPAD_REMOVED => self.disconnect(event.gdevice.which, out),
                SDL_EVENT_GAMEPAD_BUTTON_DOWN | SDL_EVENT_GAMEPAD_BUTTON_UP => {
                    let e = event.gbutton;
                    if let Some(button) = button(SDL_GamepadButton(i32::from(e.button))) {
                        self.change(e.which, Change::Button(button, e.down), us(e.timestamp), out);
                    }
                }
                SDL_EVENT_GAMEPAD_AXIS_MOTION => {
                    let e = event.gaxis;
                    if let Some(change) = axis(SDL_GamepadAxis(i32::from(e.axis)), e.value) {
                        self.change(e.which, change, us(e.timestamp), out);
                    }
                }
                SDL_EVENT_GAMEPAD_TOUCHPAD_DOWN | SDL_EVENT_GAMEPAD_TOUCHPAD_MOTION => {
                    let e = event.gtouchpad;
                    self.finger(
                        e.which,
                        e.touchpad,
                        e.finger,
                        Some(Vec2::new(e.x, e.y)),
                        us(e.timestamp),
                        out,
                    );
                }
                SDL_EVENT_GAMEPAD_TOUCHPAD_UP => {
                    let e = event.gtouchpad;
                    self.finger(e.which, e.touchpad, e.finger, None, us(e.timestamp), out);
                }
                SDL_EVENT_GAMEPAD_SENSOR_UPDATE => {
                    let e = event.gsensor;
                    let [x, y, z] = e.data;
                    let change = match SDL_SensorType(e.sensor) {
                        SDL_SENSOR_GYRO => Change::Gyro {
                            rate: Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees()),
                            sensor_us: us(e.sensor_timestamp),
                        },
                        SDL_SENSOR_ACCEL => {
                            Change::Accel { pull: Vec3::new(x, y, z) * (1.0 / STANDARD_GRAVITY) }
                        }
                        _ => return,
                    };
                    self.change(e.which, change, us(e.timestamp), out);
                }
                SDL_EVENT_JOYSTICK_BATTERY_UPDATED => {
                    let e = event.jbattery;
                    let pad = PadId(e.which.0);
                    if let (true, Ok(percent)) = (self.open.contains_key(&pad), u8::try_from(e.percent)) {
                        let charging = matches!(e.state, SDL_POWERSTATE_CHARGING | SDL_POWERSTATE_CHARGED);
                        out.push(PadEvent::Battery { pad, percent, charging });
                    }
                }
                SDL_EVENT_GAMEPAD_UPDATE_COMPLETE => {
                    let e = event.gdevice;
                    self.change(e.which, Change::Finished, us(e.timestamp), out);
                }
                _ => {}
            }
        }
    }

    fn change(&mut self, which: SDL_JoystickID, change: Change, now_us: u64, out: &mut Vec<PadEvent>) {
        self.collector.change(PadId(which.0), change, now_us, out);
    }

    fn finger(
        &mut self,
        which: SDL_JoystickID,
        touchpad: i32,
        finger: i32,
        at: Option<Vec2>,
        now_us: u64,
        out: &mut Vec<PadEvent>,
    ) {
        if let (0, Ok(finger)) = (touchpad, usize::try_from(finger)) {
            self.change(which, Change::Finger(finger, at), now_us, out);
        }
    }

    fn connect(&mut self, which: SDL_JoystickID, out: &mut Vec<PadEvent>) {
        let id = PadId(which.0);
        if self.open.contains_key(&id) {
            return;
        }
        // SAFETY: SDL checks the number and returns null if the pad is gone.
        let pad = unsafe { SDL_OpenGamepad(which) };
        if pad.is_null() {
            out.push(PadEvent::Trouble(format!(
                "A controller was found but would not open: {}",
                last_error()
            )));
            return;
        }
        self.open.insert(id, pad);
        // SAFETY: `pad` was just opened and stays open until `disconnect`.
        let info = unsafe { describe(id, pad) };
        // Opening a pad over Bluetooth can take longer than the silence that
        // counts as gone, so its time starts now.
        self.collector.connect(&info, self.now_us(), out);
    }

    fn disconnect(&mut self, which: SDL_JoystickID, out: &mut Vec<PadEvent>) {
        let id = PadId(which.0);
        if let Some(pad) = self.open.remove(&id) {
            // SAFETY: opened by `connect`, and removed here so it closes once.
            unsafe { SDL_CloseGamepad(pad) };
        }
        self.collector.disconnect(id, out);
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // SAFETY: closes what `open` and `connect` opened, once, on the same
        // thread, because `Reader` cannot leave it.
        unsafe {
            for pad in std::mem::take(&mut self.open).into_values() {
                SDL_CloseGamepad(pad);
            }
            SDL_QuitSubSystem(SDL_INIT_GAMEPAD);
        }
    }
}

/// Switches the sensors on and asks the pad what it can do.
///
/// # Safety
/// `pad` must be an open gamepad.
unsafe fn describe(id: PadId, pad: *mut SDL_Gamepad) -> PadInfo {
    // SAFETY: the caller promises `pad` is open; SDL accepts any property
    // name and gives the default for missing ones.
    unsafe {
        let sensor = |kind| SDL_GamepadHasSensor(pad, kind) && SDL_SetGamepadSensorEnabled(pad, kind, true);
        let properties = SDL_GetGamepadProperties(pad);
        let has = |name: *const c_char| SDL_GetBooleanProperty(properties, name, false);
        PadInfo {
            id,
            name: text(SDL_GetGamepadName(pad)).unwrap_or_else(|| "Controller".to_owned()),
            family: match SDL_GetRealGamepadType(pad) {
                SDL_GAMEPAD_TYPE_PS4 => PadFamily::DualShock4,
                SDL_GAMEPAD_TYPE_PS5 => PadFamily::DualSense,
                SDL_GAMEPAD_TYPE_XBOX360 | SDL_GAMEPAD_TYPE_XBOXONE => PadFamily::Xbox,
                SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_PRO => PadFamily::Nintendo,
                _ => PadFamily::Other,
            },
            abilities: PadAbilities {
                gyro: sensor(SDL_SENSOR_GYRO),
                accelerometer: sensor(SDL_SENSOR_ACCEL),
                touchpad: SDL_GetNumGamepadTouchpads(pad) > 0,
                light: has(SDL_PROP_GAMEPAD_CAP_RGB_LED_BOOLEAN),
                rumble: has(SDL_PROP_GAMEPAD_CAP_RUMBLE_BOOLEAN),
                trigger_rumble: has(SDL_PROP_GAMEPAD_CAP_TRIGGER_RUMBLE_BOOLEAN),
            },
            link: match SDL_GetGamepadConnectionState(pad) {
                SDL_JOYSTICK_CONNECTION_WIRED => Link::Cable,
                SDL_JOYSTICK_CONNECTION_WIRELESS => Link::Wireless,
                _ => Link::Unknown,
            },
        }
    }
}

fn button(button: SDL_GamepadButton) -> Option<Button> {
    Some(match button {
        SDL_GAMEPAD_BUTTON_SOUTH => Button::Bottom,
        SDL_GAMEPAD_BUTTON_EAST => Button::Right,
        SDL_GAMEPAD_BUTTON_WEST => Button::Left,
        SDL_GAMEPAD_BUTTON_NORTH => Button::Top,
        SDL_GAMEPAD_BUTTON_LEFT_STICK => Button::LeftStick,
        SDL_GAMEPAD_BUTTON_RIGHT_STICK => Button::RightStick,
        SDL_GAMEPAD_BUTTON_LEFT_SHOULDER => Button::L1,
        SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER => Button::R1,
        SDL_GAMEPAD_BUTTON_BACK => Button::Share,
        SDL_GAMEPAD_BUTTON_START => Button::Options,
        SDL_GAMEPAD_BUTTON_GUIDE => Button::Home,
        SDL_GAMEPAD_BUTTON_DPAD_UP => Button::Up,
        SDL_GAMEPAD_BUTTON_DPAD_DOWN => Button::Down,
        SDL_GAMEPAD_BUTTON_DPAD_LEFT => Button::DpadLeft,
        SDL_GAMEPAD_BUTTON_DPAD_RIGHT => Button::DpadRight,
        SDL_GAMEPAD_BUTTON_TOUCHPAD => Button::Touchpad,
        SDL_GAMEPAD_BUTTON_MISC1 => Button::Mute,
        _ => return None,
    })
}

fn axis(axis: SDL_GamepadAxis, value: i16) -> Option<Change> {
    let share = (f32::from(value) / f32::from(i16::MAX)).clamp(-1.0, 1.0);
    Some(match axis {
        SDL_GAMEPAD_AXIS_LEFTX => Change::StickX(Side::Left, share),
        SDL_GAMEPAD_AXIS_LEFTY => Change::StickY(Side::Left, share),
        SDL_GAMEPAD_AXIS_RIGHTX => Change::StickX(Side::Right, share),
        SDL_GAMEPAD_AXIS_RIGHTY => Change::StickY(Side::Right, share),
        SDL_GAMEPAD_AXIS_LEFT_TRIGGER => Change::Trigger(Side::Left, share.max(0.0)),
        SDL_GAMEPAD_AXIS_RIGHT_TRIGGER => Change::Trigger(Side::Right, share.max(0.0)),
        _ => return None,
    })
}

fn last_error() -> String {
    // SAFETY: always callable; the text stays valid until the next SDL error
    // on this thread, and it is copied at once.
    unsafe { text(SDL_GetError()) }.unwrap_or_else(|| "no reason given".to_owned())
}

/// # Safety
/// `raw` must be null or a nul-terminated string.
unsafe fn text(raw: *const c_char) -> Option<String> {
    if raw.is_null() {
        return None;
    }
    // SAFETY: not null, and the caller promises the rest.
    let text = unsafe { CStr::from_ptr(raw) }.to_string_lossy().into_owned();
    (!text.is_empty()).then_some(text)
}
