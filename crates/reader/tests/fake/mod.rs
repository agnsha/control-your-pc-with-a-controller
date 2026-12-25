//! A DualShock 4 made of bytes.
//!
//! It takes the place of the lowest layer of the controller library, the one
//! that passes reports to and from the system, so the library's own code for
//! this controller runs on reports in their real shape: short ones over
//! Bluetooth until the controller is told otherwise, then long ones with a
//! checksum; batteries, serial numbers and the factory's own measurements.
//!
//! Inside the library these functions have `_REAL` at the end of their names.
#![allow(unsafe_code, clippy::missing_safety_doc)]

use sdl3_sys::hidapi::{SDL_HID_API_BUS_BLUETOOTH, SDL_HID_API_BUS_USB, SDL_hid_device_info};
use std::ffi::{CStr, CString, c_char, c_int, c_uchar, c_void};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const SONY: u16 = 0x054C;
/// The second DualShock 4, sold since 2016.
const DUALSHOCK_4: u16 = 0x09CC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Cable,
    Bluetooth,
}

/// What one pad is, does and has been told.
#[derive(Clone, Debug)]
pub struct Pad {
    pub wire: Wire,
    /// As Windows gives it: twelve digits.
    pub serial: String,
    /// Copies of the real one that never leave the short reports.
    pub stays_short: bool,
    /// Copies that don't answer when asked for the factory's measurements.
    pub no_measurements: bool,
    /// Windows hands over short reports at the length of the longest one, with
    /// zeros behind.
    pub as_windows: bool,
    /// Sends nothing for now, as when it is too far away.
    pub quiet: bool,
    /// Sends long reports with everything in them.
    pub long: bool,
    pub buttons: [u8; 3],
    pub left_stick: (u8, u8),
    /// Turning, 16 for a degree a second.
    pub gyro: [i16; 3],
    pub finger: Option<(u16, u16)>,
    pub battery: u8,
    /// Reports it was sent that were in order.
    pub told: Vec<Vec<u8>>,
    pub times_opened: usize,
    path: CString,
    here: bool,
    next: Instant,
    clock: u16,
}

struct World {
    pads: Vec<Pad>,
    changes: u32,
}

static WORLD: Mutex<World> = Mutex::new(World { pads: Vec::new(), changes: 1 });

fn world() -> MutexGuard<'static, World> {
    WORLD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Connects a pad and gives its number.
pub fn plug(wire: Wire, set_up: impl FnOnce(&mut Pad)) -> usize {
    let mut world = world();
    let number = world.pads.len();
    let mut pad = Pad {
        wire,
        serial: "a1b2c3d4e5f6".into(),
        stays_short: false,
        no_measurements: false,
        as_windows: false,
        quiet: false,
        long: wire == Wire::Cable,
        buttons: [8, 0, 0],
        left_stick: (128, 128),
        gyro: [0; 3],
        finger: None,
        battery: 7,
        told: Vec::new(),
        times_opened: 0,
        path: CString::new(format!("fake-{number}")).unwrap(),
        here: true,
        next: Instant::now(),
        clock: 0,
    };
    set_up(&mut pad);
    world.pads.push(pad);
    world.changes += 1;
    number
}

pub fn unplug(number: usize) {
    let mut world = world();
    world.pads[number].here = false;
    world.changes += 1;
}

pub fn unplug_all() {
    let mut world = world();
    world.pads.iter_mut().for_each(|pad| pad.here = false);
    world.changes += 1;
}

pub fn pad<T>(number: usize, look: impl FnOnce(&mut Pad) -> T) -> T {
    look(&mut world().pads[number])
}

/// The checksum of Bluetooth reports, with the byte that goes before them.
fn checksum(before: u8, data: &[u8]) -> [u8; 4] {
    let mut sum = u32::MAX;
    for byte in std::iter::once(&before).chain(data) {
        sum ^= u32::from(*byte);
        for _ in 0..8 {
            sum = (sum >> 1) ^ (0xEDB8_8320 & (sum & 1).wrapping_neg());
        }
    }
    (!sum).to_le_bytes()
}

impl Pad {
    fn report(&mut self) -> Vec<u8> {
        // Four milliseconds in the controller's own steps.
        self.clock = self.clock.wrapping_add(750);
        let mut all = [0; 63];
        all[..2].copy_from_slice(&[self.left_stick.0, self.left_stick.1]);
        all[2..4].fill(128);
        all[4..7].copy_from_slice(&self.buttons);
        if !self.long {
            return [&[1], &all[..9]].concat();
        }
        all[9..11].copy_from_slice(&self.clock.to_le_bytes());
        for (i, value) in self.gyro.into_iter().chain([0, 8_192, 0]).enumerate() {
            all[12 + 2 * i..14 + 2 * i].copy_from_slice(&value.to_le_bytes());
        }
        all[29] = self.battery;
        (all[34], all[38]) = (0x80, 0x80);
        if let Some((x, y)) = self.finger {
            all[34] = 1;
            all[35] = x as u8;
            all[36] = (x >> 8) as u8 | (y << 4) as u8;
            all[37] = (y >> 4) as u8;
        }
        if self.wire == Wire::Cable {
            return [&[1], &all[..]].concat();
        }
        let mut report = [&[0x11, 0xC0, 0], &all[..]].concat();
        report.resize(74, 0);
        report.extend(checksum(0xA1, &report));
        report
    }

    fn hear(&mut self, report: &[u8]) {
        let in_order = match self.wire {
            Wire::Cable => report.len() == 32 && report[0] == 5,
            Wire::Bluetooth => {
                report.len() == 78 && report[0] == 0x11 && report[74..] == checksum(0xA2, &report[..74])
            }
        };
        if in_order {
            self.long |= !self.stays_short;
            self.told.push(report.to_vec());
        }
    }

    /// Answers a question with a number, as the real one does.
    fn answer(&mut self, number: u8) -> Option<Vec<u8>> {
        match number {
            2 | 5 if !self.no_measurements => {
                self.long |= self.wire == Wire::Bluetooth && !self.stays_short;
                let (up, down) = (8_840_i16, -8_840_i16);
                let turning = match self.wire {
                    Wire::Cable => [up, down, up, down, up, down],
                    Wire::Bluetooth => [up, up, up, down, down, down],
                };
                let numbers = [0, 0, 0].into_iter().chain(turning).chain([540, 540]);
                let numbers = numbers.chain([8_192, -8_192, 8_192, -8_192, 8_192, -8_192]);
                let mut all = vec![number];
                all.extend(numbers.flat_map(i16::to_le_bytes));
                all.resize(if number == 2 { 37 } else { 41 }, 0);
                Some(all)
            }
            0x12 => {
                let digits = |i: usize| u8::from_str_radix(&self.serial[2 * i..2 * i + 2], 16).unwrap();
                let mut all = vec![number];
                all.extend((0..6).rev().map(digits));
                all.resize(16, 0);
                Some(all)
            }
            _ => None,
        }
    }
}

#[unsafe(export_name = "SDL_hid_init_REAL")]
extern "C" fn hid_init() -> c_int {
    0
}

#[unsafe(export_name = "SDL_hid_exit_REAL")]
extern "C" fn hid_exit() -> c_int {
    0
}

#[unsafe(export_name = "SDL_hid_device_change_count_REAL")]
extern "C" fn hid_device_change_count() -> u32 {
    world().changes
}

fn wide(text: &str) -> *mut sdl3_sys::ffi::c_wchar_t {
    let letters: Vec<_> = text.chars().map(|c| c as _).chain([0]).collect();
    Box::leak(letters.into_boxed_slice()).as_mut_ptr()
}

/// A few bytes are left behind each time. It only ever runs in tests.
#[unsafe(export_name = "SDL_hid_enumerate_REAL")]
extern "C" fn hid_enumerate(_: u16, _: u16) -> *mut SDL_hid_device_info {
    let mut next = std::ptr::null_mut();
    for pad in world().pads.iter().filter(|pad| pad.here).rev() {
        let bluetooth = pad.wire == Wire::Bluetooth;
        next = Box::into_raw(Box::new(SDL_hid_device_info {
            path: pad.path.as_ptr().cast_mut(),
            vendor_id: SONY,
            product_id: DUALSHOCK_4,
            serial_number: wide(if bluetooth { &pad.serial } else { "" }),
            release_number: 0x0100,
            manufacturer_string: wide("Sony Computer Entertainment"),
            product_string: wide("Wireless Controller"),
            usage_page: 1,
            usage: 5,
            interface_number: if bluetooth { -1 } else { 3 },
            bus_type: if bluetooth { SDL_HID_API_BUS_BLUETOOTH } else { SDL_HID_API_BUS_USB },
            next,
            ..Default::default()
        }));
    }
    next
}

#[unsafe(export_name = "SDL_hid_free_enumeration_REAL")]
extern "C" fn hid_free_enumeration(_: *mut SDL_hid_device_info) {}

/// The handle is the number of the pad, counted from 1.
#[unsafe(export_name = "SDL_hid_open_path_REAL")]
unsafe extern "C" fn hid_open_path(path: *const c_char) -> *mut c_void {
    let path = unsafe { CStr::from_ptr(path) };
    let mut world = world();
    let Some(i) = world.pads.iter().position(|p| p.here && *p.path == *path) else {
        return std::ptr::null_mut();
    };
    world.pads[i].times_opened += 1;
    std::ptr::without_provenance_mut(i + 1)
}

fn with<T>(device: *mut c_void, gone: T, act: impl FnOnce(&mut Pad) -> T) -> T {
    let mut world = world();
    let pad = &mut world.pads[device.addr() - 1];
    if pad.here { act(pad) } else { gone }
}

fn fill(into: *mut c_uchar, room: usize, from: &[u8]) -> c_int {
    let count = from.len().min(room);
    unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), into, count) };
    count as c_int
}

#[unsafe(export_name = "SDL_hid_read_timeout_REAL")]
extern "C" fn hid_read_timeout(
    device: *mut c_void,
    into: *mut c_uchar,
    room: usize,
    wait_ms: c_int,
) -> c_int {
    if wait_ms > 0 {
        std::thread::sleep(Duration::from_millis(4));
    }
    with(device, -1, |pad| {
        let now = Instant::now();
        if pad.quiet || now < pad.next {
            return 0;
        }
        // What piled up is handed over at once, up to a point.
        pad.next =
            pad.next.max(now.checked_sub(Duration::from_millis(40)).unwrap()) + Duration::from_millis(4);
        let mut report = pad.report();
        if pad.as_windows && pad.wire == Wire::Bluetooth {
            report.resize(547, 0);
        }
        fill(into, room, &report)
    })
}

#[unsafe(export_name = "SDL_hid_write_REAL")]
unsafe extern "C" fn hid_write(device: *mut c_void, data: *const c_uchar, length: usize) -> c_int {
    let report = unsafe { std::slice::from_raw_parts(data, length) };
    with(device, -1, |pad| {
        pad.hear(report);
        length as c_int
    })
}

#[unsafe(export_name = "SDL_hid_get_feature_report_REAL")]
unsafe extern "C" fn hid_get_feature_report(device: *mut c_void, data: *mut c_uchar, length: usize) -> c_int {
    let number = unsafe { *data };
    with(device, -1, |pad| pad.answer(number).map_or(-1, |answer| fill(data, length, &answer)))
}

#[unsafe(export_name = "SDL_hid_set_nonblocking_REAL")]
extern "C" fn hid_set_nonblocking(_: *mut c_void, _: c_int) -> c_int {
    0
}

#[unsafe(export_name = "SDL_hid_close_REAL")]
extern "C" fn hid_close(_: *mut c_void) -> c_int {
    0
}
