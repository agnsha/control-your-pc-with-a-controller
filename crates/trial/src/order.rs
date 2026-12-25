use brain::Method;
use model::PadAbilities;

/// Every way of typing that the test compares, in the order they are listed.
pub const WAYS: [Method; 5] =
    [Method::GyroSwipe, Method::GyroPress, Method::TouchpadSwipe, Method::TwoSticks, Method::KeyByKey];

/// The name on screen.
#[must_use]
pub const fn name(way: Method) -> &'static str {
    match way {
        Method::GyroSwipe => "Tilt and swipe",
        Method::GyroPress => "Tilt and press",
        Method::TouchpadSwipe => "Touchpad swipe",
        Method::TwoSticks => "Two sticks",
        Method::KeyByKey => "Key by key",
    }
}

/// The name in the results file, which never changes.
#[must_use]
pub const fn code(way: Method) -> &'static str {
    match way {
        Method::GyroSwipe => "tilt-swipe",
        Method::GyroPress => "tilt-press",
        Method::TouchpadSwipe => "touchpad-swipe",
        Method::TwoSticks => "two-sticks",
        Method::KeyByKey => "key-by-key",
    }
}

/// Finds a way by its [`code`].
#[must_use]
pub fn from_code(wanted: &str) -> Option<Method> {
    WAYS.into_iter().find(|way| code(*way) == wanted)
}

/// Can this controller do it?
#[must_use]
pub const fn works_on(way: Method, pad: PadAbilities) -> bool {
    match way {
        Method::GyroSwipe | Method::GyroPress => pad.gyro,
        Method::TouchpadSwipe => pad.touchpad,
        Method::TwoSticks | Method::KeyByKey => true,
    }
}

/// The ways this controller can do, in today's order.
///
/// Each day and each person starts somewhere else, and every second day runs
/// backwards, so no way always goes first or always follows the same one.
#[must_use]
pub fn daily_order(pad: PadAbilities, person: u32, day: u32) -> Vec<Method> {
    let mut ways: Vec<Method> = WAYS.into_iter().filter(|w| works_on(*w, pad)).collect();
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
        assert!(ways.contains(&Method::KeyByKey) && ways.contains(&Method::TwoSticks));
    }

    #[test]
    fn over_five_days_every_way_goes_first_once() {
        for person in 0..5 {
            let mut first: Vec<&str> = (1..=5).map(|d| code(daily_order(SONY, person, d)[0])).collect();
            first.sort_unstable();
            first.dedup();
            assert_eq!(first.len(), 5, "person {person}: {first:?}");
        }
    }

    #[test]
    fn every_day_has_every_way_exactly_once() {
        for day in 1..=5 {
            let mut codes: Vec<&str> = daily_order(SONY, 2, day).iter().map(|w| code(*w)).collect();
            codes.sort_unstable();
            codes.dedup();
            assert_eq!(codes.len(), 5);
        }
    }

    #[test]
    fn codes_find_their_way_back() {
        for way in WAYS {
            assert_eq!(from_code(code(way)), Some(way));
        }
        assert_eq!(from_code("telepathy"), None);
    }

    #[test]
    fn every_way_has_its_own_name() {
        let names: std::collections::HashSet<&str> = WAYS.into_iter().map(name).collect();
        assert_eq!(names.len(), WAYS.len());
        assert!(names.iter().all(|n| n.len() > 5));
    }
}
