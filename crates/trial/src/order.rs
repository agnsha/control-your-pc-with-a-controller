use brain::Method;
use model::PadAbilities;

/// One way of typing that the test compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    /// Typing with this app.
    Ours(Method),
    /// Windows' own controller keyboard, or anything else that types into the
    /// window. The yardstick.
    Windows,
}

impl Way {
    /// Every way, in the order they are listed.
    pub const ALL: [Self; 5] = [
        Self::Ours(Method::GyroSwipe),
        Self::Ours(Method::GyroPress),
        Self::Ours(Method::TouchpadSwipe),
        Self::Ours(Method::TwoSticks),
        Self::Windows,
    ];

    /// The name on screen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ours(Method::GyroSwipe) => "Tilt and swipe",
            Self::Ours(Method::GyroPress) => "Tilt and press",
            Self::Ours(Method::TouchpadSwipe) => "Touchpad swipe",
            Self::Ours(Method::TwoSticks) => "Two sticks",
            Self::Windows => "Windows keyboard",
        }
    }

    /// The name in the results file, which never changes.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Ours(Method::GyroSwipe) => "gyro-swipe",
            Self::Ours(Method::GyroPress) => "gyro-press",
            Self::Ours(Method::TouchpadSwipe) => "touchpad-swipe",
            Self::Ours(Method::TwoSticks) => "two-sticks",
            Self::Windows => "windows",
        }
    }

    /// Finds a way by its [`Way::code`].
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.code() == code)
    }

    /// Can this controller do it?
    #[must_use]
    pub const fn works_on(self, pad: PadAbilities) -> bool {
        match self {
            Self::Ours(Method::GyroSwipe | Method::GyroPress) => pad.gyro,
            Self::Ours(Method::TouchpadSwipe) => pad.touchpad,
            Self::Ours(Method::TwoSticks) | Self::Windows => true,
        }
    }
}

/// The ways this controller can do, in today's order.
///
/// Each day and each person starts somewhere else, and every second day runs
/// backwards, so no way always goes first or always follows the same one.
#[must_use]
pub fn daily_order(pad: PadAbilities, person: u32, day: u32) -> Vec<Way> {
    let mut ways: Vec<Way> = Way::ALL.into_iter().filter(|w| w.works_on(pad)).collect();
    let count = ways.len().max(1);
    let first = person.wrapping_add(day) as usize % count;
    if day.is_multiple_of(2) {
        // Backwards from the same starting point.
        ways.rotate_left((first + 1) % count);
        ways.reverse();
    } else {
        ways.rotate_left(first);
    }
    ways
}

#[cfg(test)]
mod tests {
    use super::*;

    const SONY: PadAbilities = PadAbilities {
        gyro: true,
        accelerometer: true,
        touchpad: true,
        light: true,
        rumble: true,
        trigger_rumble: false,
    };

    #[test]
    fn an_xbox_pad_is_only_asked_for_what_it_can_do() {
        let ways = daily_order(PadAbilities::default(), 0, 1);
        assert_eq!(ways.len(), 2);
        assert!(ways.contains(&Way::Windows) && ways.contains(&Way::Ours(Method::TwoSticks)));
    }

    #[test]
    fn over_five_days_every_way_goes_first_once() {
        for person in 0..5 {
            let mut first: Vec<&str> = (1..=5).map(|d| daily_order(SONY, person, d)[0].code()).collect();
            first.sort_unstable();
            first.dedup();
            assert_eq!(first.len(), 5, "person {person}: {first:?}");
        }
    }

    #[test]
    fn every_day_has_every_way_exactly_once() {
        for day in 1..=5 {
            let mut codes: Vec<&str> = daily_order(SONY, 2, day).iter().map(|w| w.code()).collect();
            codes.sort_unstable();
            codes.dedup();
            assert_eq!(codes.len(), 5);
        }
    }

    #[test]
    fn codes_find_their_way_back() {
        for way in Way::ALL {
            assert_eq!(Way::from_code(way.code()), Some(way));
        }
        assert_eq!(Way::from_code("telepathy"), None);
    }
}
