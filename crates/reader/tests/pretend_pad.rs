//! A made-up DualShock 4 and a made-up Xbox pad, plugged into the real
//! controller library, read by the real reader.
#![allow(unsafe_code, clippy::unwrap_used)] // Helpers of a test.

use model::{Button, Feel, PadEvent, PadFamily, PadRecord, Vec2};
use reader::Reader;
use sdl3_sys::everything::*;
use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;

/// What the pretend motors and light were told.
static FELT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// # Safety
/// Only for SDL to call.
unsafe extern "C" fn rumble(_: *mut c_void, slow: u16, fast: u16) -> bool {
    FELT.lock().unwrap().push(format!("slow {} fast {}", slow > 0, fast > 0));
    true
}

/// # Safety
/// Only for SDL to call.
unsafe extern "C" fn light(_: *mut c_void, red: u8, green: u8, blue: u8) -> bool {
    FELT.lock().unwrap().push(format!("light {red} {green} {blue}"));
    true
}

struct Virtual {
    id: SDL_JoystickID,
    pad: *mut SDL_Joystick,
}

impl Virtual {
    fn plug_in(vendor: u16, product: u16, with_motion: bool) -> Self {
        let fingers = SDL_VirtualJoystickTouchpadDesc { nfingers: 2, ..Default::default() };
        let sensors = [SDL_SENSOR_GYRO, SDL_SENSOR_ACCEL]
            .map(|r#type| SDL_VirtualJoystickSensorDesc { r#type, ..Default::default() });
        let extras = u16::from(with_motion);
        let desc = SDL_VirtualJoystickDesc {
            version: size_of::<SDL_VirtualJoystickDesc>() as u32,
            r#type: SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16,
            vendor_id: vendor,
            product_id: product,
            naxes: SDL_GAMEPAD_AXIS_COUNT.0 as u16,
            nbuttons: SDL_GAMEPAD_BUTTON_COUNT.0 as u16,
            name: c"Pretend pad".as_ptr(),
            ntouchpads: extras,
            touchpads: if with_motion { &raw const fingers } else { ptr::null() },
            nsensors: extras * 2,
            sensors: if with_motion { sensors.as_ptr() } else { ptr::null() },
            Rumble: Some(rumble),
            SetLED: Some(light),
            ..Default::default()
        };
        // SAFETY: the description lives until the call returns; SDL copies it.
        let id = unsafe { SDL_AttachVirtualJoystick(&raw const desc) };
        assert_ne!(id.0, 0, "the pretend pad was refused");
        // SAFETY: the number was just handed out.
        let pad = unsafe { SDL_OpenJoystick(id) };
        assert_ne!(pad, ptr::null_mut());
        Self { id, pad }
    }

    fn axis(&self, axis: SDL_GamepadAxis, value: i16) {
        // SAFETY: the pad is open until `unplug`.
        assert!(unsafe { SDL_SetJoystickVirtualAxis(self.pad, axis.0, value) });
    }

    fn button(&self, button: SDL_GamepadButton, down: bool) {
        // SAFETY: as above.
        assert!(unsafe { SDL_SetJoystickVirtualButton(self.pad, button.0, down) });
    }

    /// Turning in radians a second, for a pad that lies flat.
    fn motion(&self, turning: [f32; 3], at_ns: u64) {
        // SAFETY: the pad is open, and the numbers outlive each call.
        unsafe {
            for (sensor, numbers) in [(SDL_SENSOR_GYRO, turning), (SDL_SENSOR_ACCEL, [0.0, 9.806_65, 0.0])] {
                assert!(SDL_SendJoystickVirtualSensorData(self.pad, sensor, at_ns, numbers.as_ptr(), 3));
            }
        }
    }

    fn unplug(self) {
        // SAFETY: closes and removes what `plug_in` made, once.
        unsafe {
            SDL_CloseJoystick(self.pad);
            assert!(SDL_DetachVirtualJoystick(self.id));
        }
    }
}

fn listen(reader: &mut Reader, rounds: u32) -> Vec<PadEvent> {
    let mut events = Vec::new();
    for _ in 0..rounds {
        reader.wait(&mut events);
    }
    events
}

fn last_record(events: &[PadEvent]) -> Option<PadRecord> {
    events.iter().rev().find_map(|e| if let PadEvent::Record(r) = e { Some(*r) } else { None })
}

/// One test, because the controller library is shared by the whole process.
#[test]
fn pads_are_found_read_and_lost() {
    let mut reader = Reader::open().unwrap();

    let sony = Virtual::plug_in(0x054c, 0x09cc, true);
    let mut events = listen(&mut reader, 5);
    assert_eq!(events, [], "its sensors are checked first");
    for i in 1..3 {
        sony.motion([0.001 * i as f32, 0.0, 0.0], i * 1_000_000);
        events.extend(listen(&mut reader, 3));
    }
    let Some(PadEvent::Connected(info)) = events.iter().find(|e| matches!(e, PadEvent::Connected(_))) else {
        panic!("no controller found: {events:?}")
    };
    assert_eq!(info.family, PadFamily::DualShock4);
    assert!(info.abilities.gyro && info.abilities.accelerometer && info.abilities.touchpad, "{info:?}");

    sony.axis(SDL_GAMEPAD_AXIS_LEFTX, i16::MAX);
    sony.axis(SDL_GAMEPAD_AXIS_RIGHTY, i16::MIN);
    sony.axis(SDL_GAMEPAD_AXIS_RIGHT_TRIGGER, i16::MAX);
    sony.button(SDL_GAMEPAD_BUTTON_SOUTH, true);
    // SAFETY: the pad is open, and the three numbers outlive each call.
    unsafe {
        assert!(SDL_SetJoystickVirtualTouchpad(sony.pad, 0, 0, true, 0.25, 0.75, 1.0));
    }
    sony.motion([0.0, -std::f32::consts::FRAC_PI_2, 0.0], 5_000_000);
    let events = listen(&mut reader, 5);
    let motion = events
        .iter()
        .find_map(|e| if let PadEvent::Record(r) = e { r.motion } else { None })
        .expect("motion was reported");
    assert!((motion.gyro.y + 90.0).abs() < 0.01, "{motion:?}");
    assert!((motion.accel.unwrap().y - 1.0).abs() < 0.001, "{motion:?}");
    assert_eq!(motion.sensor_time_us, 5_000);
    let now = last_record(&events).unwrap();
    assert_eq!(now.left_stick, Vec2::new(1.0, 0.0));
    assert_eq!(now.right_stick, Vec2::new(0.0, -1.0));
    assert_eq!(now.right_trigger, 1.0);
    assert!(now.buttons.has(Button::Bottom));
    assert_eq!(now.touches[0].unwrap().at, Vec2::new(0.25, 0.75));

    let id = model::PadId(sony.id.0);
    assert!(info.abilities.rumble && info.abilities.light, "{info:?}");
    FELT.lock().unwrap().clear();
    reader.feel(id, Feel::Tick);
    reader.feel(id, Feel::Light(1, 2, 3));
    reader.feel(model::PadId(99), Feel::Buzz);
    listen(&mut reader, 60);
    let felt = std::mem::take(&mut *FELT.lock().unwrap());
    assert_eq!(
        felt,
        ["slow false fast true", "light 1 2 3", "slow false fast false"],
        "and it stops by itself"
    );

    let mut news = SDL_Event::default();
    news.jbattery = SDL_JoyBatteryEvent {
        r#type: SDL_EVENT_JOYSTICK_BATTERY_UPDATED,
        which: sony.id,
        state: SDL_POWERSTATE_ON_BATTERY,
        percent: 15,
        ..Default::default()
    };
    // SAFETY: a complete event, which SDL copies.
    assert!(unsafe { SDL_PushEvent(&raw mut news) });
    let events = listen(&mut reader, 5);
    assert!(events.contains(&PadEvent::Battery { pad: id, percent: 15, charging: false }), "{events:?}");

    let xbox = Virtual::plug_in(0x045e, 0x0b13, false);
    let events = listen(&mut reader, 5);
    let found =
        events.iter().find_map(|e| if let PadEvent::Connected(i) = e { Some(i) } else { None }).unwrap();
    assert_eq!(found.family, PadFamily::Xbox);
    assert!(!found.abilities.gyro && !found.abilities.touchpad);

    let sony_id = sony.id.0;
    sony.unplug();
    let events = listen(&mut reader, 5);
    assert!(events.contains(&PadEvent::Lost(model::PadId(sony_id))), "{events:?}");
    xbox.unplug();
    listen(&mut reader, 5);
}
