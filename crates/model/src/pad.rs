use crate::{Vec2, Vec3};

/// One connected controller. Numbers are not reused while the app runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PadId(pub u32);

/// Every button, named by where it sits, not by what is printed on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Button {
    /// Cross on PlayStation, A on Xbox.
    Bottom,
    /// Circle on PlayStation, B on Xbox.
    Right,
    /// Square on PlayStation, X on Xbox.
    Left,
    /// Triangle on PlayStation, Y on Xbox.
    Top,
    /// Pressing the left stick in.
    LeftStick,
    /// Pressing the right stick in.
    RightStick,
    /// Left shoulder button.
    L1,
    /// Right shoulder button.
    R1,
    /// Share, Create, View or minus.
    Share,
    /// Options, Menu or plus.
    Options,
    /// The PlayStation or Xbox logo. The app leaves it alone.
    Home,
    /// D-pad up.
    Up,
    /// D-pad down.
    Down,
    /// D-pad left.
    DpadLeft,
    /// D-pad right.
    DpadRight,
    /// Pressing the touchpad in.
    Touchpad,
    /// The microphone button on a DualSense.
    Mute,
}

impl Button {
    /// Every button, in a fixed order.
    pub const ALL: [Self; 17] = [
        Self::Bottom,
        Self::Right,
        Self::Left,
        Self::Top,
        Self::LeftStick,
        Self::RightStick,
        Self::L1,
        Self::R1,
        Self::Share,
        Self::Options,
        Self::Home,
        Self::Up,
        Self::Down,
        Self::DpadLeft,
        Self::DpadRight,
        Self::Touchpad,
        Self::Mute,
    ];
}

/// Which buttons are down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonSet(u32);

impl ButtonSet {
    /// Nothing pressed.
    pub const EMPTY: Self = Self(0);

    /// The set as a number, for recordings.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Rebuilds a set from [`ButtonSet::bits`].
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Is this button down?
    #[must_use]
    pub const fn has(self, button: Button) -> bool {
        self.0 & (1 << button as u32) != 0
    }

    /// Marks a button as down or up.
    pub const fn set(&mut self, button: Button, down: bool) {
        if down {
            self.0 |= 1 << button as u32;
        } else {
            self.0 &= !(1 << button as u32);
        }
    }

    /// The same set with one more button down.
    #[must_use]
    pub const fn with(mut self, button: Button) -> Self {
        self.set(button, true);
        self
    }

    /// Buttons down here that were up in `before`.
    #[must_use]
    pub const fn newly_down(self, before: Self) -> Self {
        Self(self.0 & !before.0)
    }
}

/// A finger on the touchpad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// From the top-left corner (0, 0) to the bottom-right (1, 1).
    pub at: Vec2,
}

/// One reading of the motion sensors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionSample {
    /// Turning rate in degrees a second. Positive `x` tips the front up,
    /// positive `y` turns left, positive `z` rolls left.
    pub gyro: Vec3,
    /// Push felt by the pad, in units of gravity. A pad lying flat feels +1 `y`.
    pub accel: Option<Vec3>,
    /// The controller's own clock, which is steadier than the PC's.
    pub sensor_time_us: u64,
}

/// One reading from any controller. The same shape for every brand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadRecord {
    /// Which controller.
    pub pad: PadId,
    /// When the PC received it. Never "now".
    pub time_us: u64,
    /// Buttons that are down.
    pub buttons: ButtonSet,
    /// -1 to 1 each way, down is positive.
    pub left_stick: Vec2,
    /// -1 to 1 each way, down is positive.
    pub right_stick: Vec2,
    /// 0 is untouched, 1 is all the way in.
    pub left_trigger: f32,
    /// 0 is untouched, 1 is all the way in.
    pub right_trigger: f32,
    /// Present only when this reading brought new motion data.
    pub motion: Option<MotionSample>,
    /// Up to two fingers.
    pub touches: [Option<Touch>; 2],
}

impl PadRecord {
    /// A controller nobody is touching.
    #[must_use]
    pub const fn at_rest(pad: PadId, time_us: u64) -> Self {
        Self {
            pad,
            time_us,
            buttons: ButtonSet::EMPTY,
            left_stick: Vec2::ZERO,
            right_stick: Vec2::ZERO,
            left_trigger: 0.0,
            right_trigger: 0.0,
            motion: None,
            touches: [None, None],
        }
    }
}

/// What a controller can do. Parts ask this, never "is it a PlayStation pad?".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadAbilities {
    /// Senses turning.
    pub gyro: bool,
    /// Senses which way is down.
    pub accelerometer: bool,
    /// Has a touchpad.
    pub touchpad: bool,
    /// Has a light that can change colour.
    pub light: bool,
    /// Can shake.
    pub rumble: bool,
    /// Can shake each trigger on its own.
    pub trigger_rumble: bool,
}

/// Used only to print the right button names on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadFamily {
    /// Cross, Circle, Square, Triangle; Share and Options.
    DualShock4,
    /// Cross, Circle, Square, Triangle; Create and Options.
    DualSense,
    /// A, B, X, Y; View and Menu.
    Xbox,
    /// B, A, Y, X; minus and plus.
    Nintendo,
    /// Anything else, named like an Xbox pad.
    Other,
}

/// How the controller reaches the PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// USB cable.
    Cable,
    /// Bluetooth or a dongle.
    Wireless,
    /// The controller did not say.
    Unknown,
}

/// What is known about a controller when it connects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadInfo {
    /// Its number.
    pub id: PadId,
    /// The name it gives itself.
    pub name: String,
    /// For button names on screen.
    pub family: PadFamily,
    /// What it can do.
    pub abilities: PadAbilities,
    /// Cable or wireless.
    pub link: Link,
}

/// Everything the reader reports.
#[derive(Clone, Debug, PartialEq)]
pub enum PadEvent {
    /// A controller is ready to use.
    Connected(PadInfo),
    /// A controller went away or went silent.
    Lost(PadId),
    /// A new reading.
    Record(PadRecord),
    /// How full the battery is.
    Battery {
        /// Whose battery.
        pad: PadId,
        /// 0 to 100.
        percent: u8,
        /// Being filled up, or full on the cable.
        charging: bool,
    },
    /// Something the reader could not do, in words for the screen.
    Trouble(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_has_its_own_place_in_the_set() {
        for one in Button::ALL {
            let set = ButtonSet::EMPTY.with(one);
            for other in Button::ALL {
                assert_eq!(set.has(other), one == other, "{one:?} and {other:?}");
            }
        }
    }

    #[test]
    fn newly_down_ignores_buttons_that_were_held() {
        let before = ButtonSet::EMPTY.with(Button::L1);
        let now = before.with(Button::Top);
        assert_eq!(now.newly_down(before), ButtonSet::EMPTY.with(Button::Top));
        assert_eq!(before.newly_down(now), ButtonSet::EMPTY);
    }
}
