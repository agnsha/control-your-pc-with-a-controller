//! A made-up DualShock 4 and a made-up Xbox pad, plugged into the real
//! controller library, read by the real reader.
#![allow(unsafe_code)]

use model::{Button, PadEvent, PadFamily, PadRecord, Vec2};
use reader::Reader;
use sdl3_sys::everything::*;
use std::ptr;

struct Virtual {
    id: SDL_JoystickID,
    pad: *mut SDL_Joystick,
}

impl Virtual {
    fn plug_in(vendor: u16, product: u16, with_motion: bool) -> Self {
        let mut fingers = SDL_VirtualJoystickTouchpadDesc::default();
        fingers.nfingers = 2;
        let mut sensors = [SDL_VirtualJoystickSensorDesc::default(); 2];
        sensors[0].r#type = SDL_SENSOR_GYRO;
        sensors[1].r#type = SDL_SENSOR_ACCEL;
        let mut desc = SDL_VirtualJoystickDesc::default();
        desc.version = size_of::<SDL_VirtualJoystickDesc>() as u32;
        desc.r#type = SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16;
        desc.vendor_id = vendor;
        desc.product_id = product;
        desc.naxes = SDL_GAMEPAD_AXIS_COUNT.0 as u16;
        desc.nbuttons = SDL_GAMEPAD_BUTTON_COUNT.0 as u16;
        desc.name = c"Pretend pad".as_ptr();
        if with_motion {
            desc.ntouchpads = 1;
            desc.touchpads = &raw const fingers;
            desc.nsensors = 2;
            desc.sensors = sensors.as_ptr();
        }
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

fn last_record(events: &[PadEvent]) -> PadRecord {
    events.iter().rev().find_map(|e| if let PadEvent::Record(r) = e { Some(*r) } else { None }).unwrap()
}

/// One test, because the controller library is shared by the whole process.
#[test]
fn pads_are_found_read_and_lost() {
    let mut reader = Reader::open().unwrap();

    let sony = Virtual::plug_in(0x054c, 0x09cc, true);
    let events = listen(&mut reader, 5);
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
        let quarter_turn = [0.0_f32, -std::f32::consts::FRAC_PI_2, 0.0];
        assert!(SDL_SendJoystickVirtualSensorData(sony.pad, SDL_SENSOR_GYRO, 5_000_000, quarter_turn.as_ptr(), 3));
        let lying_flat = [0.0_f32, 9.806_65, 0.0];
        assert!(SDL_SendJoystickVirtualSensorData(sony.pad, SDL_SENSOR_ACCEL, 5_000_000, lying_flat.as_ptr(), 3));
    }
    let events = listen(&mut reader, 5);
    let motion = events
        .iter()
        .find_map(|e| if let PadEvent::Record(r) = e { r.motion } else { None })
        .expect("motion was reported");
    assert!((motion.gyro.y + 90.0).abs() < 0.01, "{motion:?}");
    assert!((motion.accel.unwrap().y - 1.0).abs() < 0.001, "{motion:?}");
    assert_eq!(motion.sensor_time_us, 5_000);
    let now = last_record(&events);
    assert_eq!(now.left_stick, Vec2::new(1.0, 0.0));
    assert_eq!(now.right_stick, Vec2::new(0.0, -1.0));
    assert_eq!(now.right_trigger, 1.0);
    assert!(now.buttons.has(Button::Bottom));
    assert_eq!(now.touches[0].unwrap().at, Vec2::new(0.25, 0.75));

    let xbox = Virtual::plug_in(0x045e, 0x0b13, false);
    let events = listen(&mut reader, 5);
    let found = events.iter().find_map(|e| if let PadEvent::Connected(i) = e { Some(i) } else { None }).unwrap();
    assert_eq!(found.family, PadFamily::Xbox);
    assert!(!found.abilities.gyro && !found.abilities.touchpad);

    let sony_id = sony.id.0;
    sony.unplug();
    let events = listen(&mut reader, 5);
    assert!(events.contains(&PadEvent::Lost(model::PadId(sony_id))), "{events:?}");
    xbox.unplug();
    listen(&mut reader, 5);
}
