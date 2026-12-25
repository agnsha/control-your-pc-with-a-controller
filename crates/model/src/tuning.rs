//! Every threshold in the app, with its unit and its reason.
//!
//! Nothing outside this file may hold an unexplained number.

/// Turning the gyro into aiming.
pub mod motion {
    /// Degrees per second. Below this speed, movement is scaled down in
    /// proportion, because a resting hand trembles at about 1 to 2.
    pub const TREMOR_SPEED: f32 = 2.5;
    /// Degrees per second. Movement this slow or slower is fully smoothed.
    pub const SMOOTH_BELOW: f32 = 4.0;
    /// Degrees per second. Movement this fast or faster is not smoothed at
    /// all, so quick moves never lag.
    pub const DIRECT_ABOVE: f32 = 12.0;
    /// Seconds. How long smoothing spreads slow movement; under the 50 ms
    /// that people start to notice.
    pub const SMOOTH_TIME: f32 = 0.04;
    /// Seconds. A longer gap between readings moves nothing, so the pointer
    /// never jumps to catch up after a Bluetooth gap.
    pub const LONGEST_GAP: f32 = 0.05;
    /// Degrees per second. Faster than any pad can report; larger is a fault.
    pub const FASTEST_REAL: f32 = 4000.0;

    /// Seconds of stillness looked at in one go.
    pub const STILL_WINDOW: f32 = 0.5;
    /// Readings. Fewer than this in a window say nothing about stillness.
    pub const STILL_MIN_SAMPLES: u32 = 20;
    /// Degrees per second, lowest to highest in a window. Sensor noise on a
    /// table is about 0.3; the steadiest hand is above 2.
    pub const STILL_GYRO_SPREAD: f32 = 1.2;
    /// Units of gravity, lowest to highest in a window. Noise is about 0.01.
    pub const STILL_ACCEL_SPREAD: f32 = 0.035;
    /// Still windows in a row before a small correction is trusted.
    pub const STILL_WINDOWS_SMALL: u32 = 2;
    /// Still windows in a row before a large correction is trusted. Slow,
    /// steady aiming can look still, but not for three seconds.
    pub const STILL_WINDOWS_LARGE: u32 = 6;
    /// Degrees per second. Corrections up to this size count as small.
    pub const SMALL_CORRECTION: f32 = 1.0;
    /// Degrees per second. No working gyro drifts more than this, so a
    /// steadier reading above it means the pad really is turning.
    pub const LARGEST_DRIFT: f32 = 12.0;

    /// Seconds the "hold still" button measures for.
    pub const HOLD_STILL_TIME: f32 = 1.5;
    /// Degrees per second, lowest to highest while holding still. Looser than
    /// the automatic check, because the person said the pad is still.
    pub const HOLD_STILL_SPREAD: f32 = 5.0;

    /// Seconds for the sense of "down" to follow the accelerometer. Slow
    /// enough that shaking the pad does not tilt it.
    pub const GRAVITY_TIME: f32 = 0.6;
    /// Units of gravity. The accelerometer is trusted for "down" only when it
    /// feels close to exactly one gravity.
    pub const GRAVITY_TOLERANCE: f32 = 0.25;
    /// How far turning the pad may lean out of level and still count fully as
    /// turning left or right. 1.41 allows about 45 degrees.
    pub const LEAN_ALLOWANCE: f32 = 1.41;
}

/// Guessing words.
pub mod guess {
    /// Guesses offered: one typed, two more to pick from.
    pub const OFFERED: usize = 3;
    /// How much the language counts against the hand. 1 would trust word
    /// statistics exactly as much as the measured movement.
    pub const LANGUAGE_WEIGHT: f32 = 1.0;
    /// Natural-log cost of a word pair the list has never seen, on top of the
    /// single-word cost. Matches the 15% share used when the list was built.
    pub const UNSEEN_PAIR_COST: f32 = 1.9;

    /// Key widths between points of a swipe once it is evened out.
    pub const SWIPE_SPACING: f32 = 0.25;
    /// Points. Longer swipes are evened out with wider spacing instead.
    pub const SWIPE_MAX_POINTS: usize = 160;
    /// Key widths. How far from a letter's centre a swipe usually turns.
    pub const SWIPE_LETTER_SPREAD: f32 = 0.42;
    /// Key widths. How far a swipe strays from the line between two letters.
    pub const SWIPE_LINE_SPREAD: f32 = 0.45;
    /// Points along the line are not independent, so each counts for this much.
    pub const SWIPE_LINE_WEIGHT: f32 = 0.35;
    /// Key widths. Words starting or ending further away than this from the
    /// swipe's ends are not considered.
    pub const SWIPE_END_REACH: f32 = 1.7;
    /// Key widths. The same limit when the thumb could not see the keys.
    pub const SWIPE_END_REACH_BLIND: f32 = 2.6;
    /// Key widths. How far off a whole swipe may sit when made blind, on a
    /// touchpad. A sharp shape in the wrong place can then still win.
    pub const BLIND_OFFSET_SPREAD: f32 = 0.8;
    /// Words that get the slower second look for blind swipes.
    pub const BLIND_SHORTLIST: usize = 150;
    /// How strongly a swipe much longer or shorter than the word counts
    /// against it, as a spread of the natural log of the two lengths.
    pub const SWIPE_LENGTH_SPREAD: f32 = 0.25;

    /// Key widths. How far from the wanted key a press usually lands.
    pub const PRESS_SPREAD: f32 = 0.5;
    /// Key widths. A press this close to the centre always types that key.
    pub const PRESS_CERTAIN: f32 = 0.33;
    /// Cost for each letter a finished word still needs, so near-complete
    /// words come first.
    pub const MISSING_LETTER_COST: f32 = 0.35;
    /// Smallest share of belief any letter keeps, so an unusual word can
    /// always be typed.
    pub const LETTER_FLOOR: f32 = 0.02;
}

/// Typing with the pad.
pub mod typing {
    /// Trigger travel, 0 to 1. A light pull that steadies the pointer.
    pub const TRIGGER_TOUCHED: f32 = 0.08;
    /// Trigger travel that counts as a press.
    pub const TRIGGER_PRESS: f32 = 0.5;
    /// Trigger travel that ends a press. Lower than the press point, so a
    /// finger resting near it does not chatter.
    pub const TRIGGER_RELEASE: f32 = 0.35;
    /// Microseconds. How long a light pull keeps the pointer steady. Long
    /// enough for any real press, short enough that a resting finger does not
    /// leave the pointer stuck.
    pub const STEADY_US: u64 = 220_000;
    /// Microseconds after a press while its jolt still moves the pad.
    pub const JOLT_US: u64 = 45_000;
    /// Share of movement let through while steadying.
    pub const STEADY_SHARE: f32 = 0.12;

    /// Degrees of turning for each key width, slowest to fastest. The middle
    /// one crosses the keyboard in about 27 degrees, an easy wrist turn.
    pub const DEGREES_PER_KEY: [f32; 5] = [4.2, 3.2, 2.5, 1.9, 1.45];
    /// The middle of [`DEGREES_PER_KEY`].
    pub const DEFAULT_AIM_SPEED: usize = 2;
    /// Key widths the pointer must favour a new key by before the highlight
    /// moves, so it does not flicker on a border.
    pub const HOVER_STICKINESS: f32 = 0.08;

    /// Key widths from the first letter before a press becomes a swipe.
    pub const SWIPE_STARTS_AFTER: f32 = 0.7;
    /// Key widths. A finger that moved less than this on the touchpad was
    /// only looking for its place.
    pub const TOUCH_SWIPE_LEAST: f32 = 0.9;
    /// Key widths between remembered points of a swipe.
    pub const TRAIL_STEP: f32 = 0.04;
    /// Points. A longer swipe drops every second point, so it never grows.
    pub const TRAIL_MOST: usize = 2048;
    /// Key widths of slack around the keyboard on the touchpad's edges, so
    /// the outer keys are not right at the rim.
    pub const TOUCH_MARGIN: f32 = 0.35;

    /// Stick travel ignored around the middle, 0 to 1. Worn sticks rest at
    /// up to about 0.1.
    pub const STICK_DEAD: f32 = 0.14;
    /// Stretches the round stick area so its diagonals reach corner keys.
    pub const STICK_REACH: f32 = 1.3;
    /// Key widths a stick must favour a new key by. Larger than for the
    /// pointer, because thumbs wobble on a spring.
    pub const STICK_STICKINESS: f32 = 0.22;

    /// Microseconds before a held Backspace starts repeating.
    pub const REPEAT_AFTER_US: u64 = 450_000;
    /// Microseconds between repeats.
    pub const REPEAT_EVERY_US: u64 = 70_000;

    /// Microseconds before a held D-pad starts hopping on.
    pub const HOP_AFTER_US: u64 = 350_000;
    /// Microseconds between hops.
    pub const HOP_EVERY_US: u64 = 90_000;
    /// Stick travel, 0 to 1, that counts as a hop.
    pub const HOP_STICK: f32 = 0.6;

    /// Characters of typed text kept in memory, to know the word before.
    pub const REMEMBERED_TEXT: usize = 200;
}

/// Reading controllers.
pub mod reading {
    /// Milliseconds the reader sleeps at most before it looks again.
    pub const WAIT_MS: i32 = 2;
    /// Milliseconds it sleeps at once while nobody touches the controller.
    /// The library's own waiting wakes up every millisecond. What the pad
    /// sends meanwhile is kept, so nothing is lost, only late by this much.
    pub const REST_NAP_MS: u64 = 8;
    /// Microseconds. A controller with nothing new to say is reported again
    /// this often, so held buttons can repeat.
    pub const HEARTBEAT_US: u64 = 8_000;
    /// Microseconds of silence after which a controller that normally never
    /// stops talking counts as gone. PlayStation and Switch pads send
    /// readings all the time; Xbox pads go quiet when untouched.
    pub const SILENCE_US: u64 = 250_000;
    /// Microseconds a controller gets to prove its motion sensors, before it is
    /// opened again or used without them.
    pub const CHECK_US: u64 = 700_000;
    /// In units of gravity. Less than this for that long means that there is no
    /// sensor: even a thrown controller falls for a shorter time.
    pub const NO_PULL: f32 = 0.3;
    /// Times a controller is opened for that at most.
    pub const CHECKS: u32 = 3;
    /// Microseconds between two readings that count as a hole. A DualShock 4
    /// sends one every 4 to 16 milliseconds, also over Bluetooth.
    pub const GAP_US: u64 = 60_000;
    /// So many holes within the time below mean a weak signal.
    pub const WEAK_GAPS: u32 = 4;
    /// Microseconds.
    pub const WEAK_WITHIN_US: u64 = 10_000_000;
    /// Microseconds before saying it again.
    pub const WEAK_AGAIN_US: u64 = 300_000_000;
}

/// Showing pictures.
pub mod showing {
    /// Microseconds that the ring around the pointer is there.
    pub const FOUND_US: u64 = 1_000_000;
    /// Microseconds without a hand after which the light goes out.
    pub const SLEEPS_AFTER_US: u64 = 45_000_000;
    /// Degrees a second. A controller on a table seems to turn a little.
    pub const PICKED_UP: f32 = 12.0;
    /// Microseconds from a click until what was learned is written down.
    pub const KEEP_LEARNED_US: u64 = 20_000_000;
    /// Pixels, before enlarging. A real mouse that moves this far while typing
    /// was moved on purpose; a bump against the desk moves it less.
    pub const MOUSE_MOVED: f32 = 24.0;
    /// Microseconds between pictures at least. Faster than most screens, and
    /// it leaves the processor alone in between.
    pub const PICTURE_EVERY_US: u64 = 7_000;
    /// Steps of the progress bar. Smaller changes are not worth a picture.
    pub const PROGRESS_STEPS: f32 = 500.0;
    /// Microseconds that L1 is held before the list of quick actions shows.
    /// Whoever knows them by heart never sees it.
    pub const QUICK_AFTER_US: u64 = 350_000;
    /// Microseconds to put the controller down before measuring how much it
    /// seems to turn.
    pub const PUT_DOWN_US: u64 = 3_000_000;
    /// Microseconds that a sign stays at least.
    pub const SIGN_US: u64 = 1_500_000;
    /// Microseconds more for each letter on it.
    pub const SIGN_LETTER_US: u64 = 45_000;
    /// Width of the floating keyboard as a share of the screen.
    pub const KEYBOARD_SHARE: f32 = 0.44;
    /// Pixels, before enlarging. The keyboard is never narrower.
    pub const KEYBOARD_LEAST: f32 = 620.0;
}

/// Moving around the PC.
pub mod moving {
    /// A button with a second job does it after being held this long. Longer
    /// than an ordinary press, shorter than waiting.
    pub const HOLD_FOR_SECOND_US: u64 = 350_000;

    /// Seconds. A longer gap between readings moves nothing.
    pub const LONGEST_GAP: f32 = 0.05;
    /// Stick travel ignored around the middle, 0 to 1.
    pub const STICK_DEAD: f32 = 0.12;
    /// Stick travel that counts as let go after a change of mode. A little
    /// more than the dead zone, so that a worn stick still works.
    pub const STICK_RESTS: f32 = 0.2;
    /// Bends the stick's travel, so small pushes are slow and exact.
    pub const STICK_CURVE: f32 = 2.25;
    /// The same for scrolling.
    pub const SCROLL_CURVE: f32 = 2.2;
    /// Screen widths a second at full push, before it is held there.
    pub const POINTER_SPEED: f32 = 0.52;
    /// Share of the speed left while the left trigger is held on a pad
    /// without a gyro.
    pub const SLOWED: f32 = 0.3;
    /// Wheel notches a second at full push.
    pub const SCROLL_SPEED: f32 = 28.0;
    /// Degrees of tilting that cross the screen from left to right.
    pub const TILT_ACROSS: f32 = 30.0;
    /// Screen widths the pointer moves for one slide across the touchpad.
    pub const TOUCH_ACROSS: f32 = 0.8;
    /// Wheel notches for one slide with two fingers from top to bottom.
    pub const TOUCH_SCROLL: f32 = 12.0;
    /// Shares of the touchpad's width. Two fingers that moved this far show
    /// what they are up to.
    pub const GESTURE_KNOWN: f32 = 0.03;
    /// Share of the width that two fingers move apart for one step of zoom.
    pub const ZOOM_STEP: f32 = 0.05;
    /// Share of the width that a swipe back or forward needs.
    pub const SWIPE_ACROSS: f32 = 0.2;
    /// Microseconds after which moving sideways is scrolling and not a swipe.
    pub const SWIPE_WITHIN_US: u64 = 260_000;

    /// Microseconds the right button is held to mean Back instead of Esc.
    pub const HOLD_FOR_BACK_US: u64 = 500_000;
    /// Microseconds that Share and Options are held to switch off or on.
    pub const HOLD_FOR_OFF_US: u64 = 1_000_000;
    /// Microseconds before a held arrow key repeats, as Windows does.
    pub const REPEAT_AFTER_US: u64 = 400_000;
    /// Microseconds between repeated arrow keys.
    pub const REPEAT_EVERY_US: u64 = 45_000;
    /// Microseconds before held volume repeats.
    pub const VOLUME_AFTER_US: u64 = 300_000;
    /// Microseconds between volume steps.
    pub const VOLUME_EVERY_US: u64 = 90_000;
    /// Microseconds before switching windows goes on by itself.
    pub const SWITCH_AFTER_US: u64 = 500_000;
    /// Microseconds between windows while the stick is held.
    pub const SWITCH_EVERY_US: u64 = 260_000;
    /// Microseconds that the wheel remembers its choice after the stick is back
    /// in the middle.
    pub const WHEEL_KEEPS_US: u64 = 350_000;
    /// Microseconds between steps along a row of windows or apps.
    pub const PICK_EVERY_US: u64 = 160_000;
    /// Microseconds within which such a row has opened, also on a slow PC.
    pub const ROW_OPENS_US: u64 = 1_200_000;
    /// Microseconds without use after which the sticks move the pointer again.
    pub const ROW_CLOSES_US: u64 = 8_000_000;
    /// The quick menu goes away after this long without use. Long, because
    /// it is read from across the room.
    pub const MENU_CLOSES_US: u64 = 60_000_000;
    /// The longest that drag lock holds the mouse button down.
    pub const DRAG_LOCK_US: u64 = 60_000_000;
    /// Microseconds without use after which speaking is over.
    pub const WRITING_CLOSES_US: u64 = 10_000_000;
    /// Stick travel, 0 to 1, that counts as a push in quick actions.
    pub const PUSH: f32 = 0.6;

    /// Microseconds before a held arrow goes on to the next button.
    pub const HOP_AFTER_US: u64 = 350_000;
    /// Microseconds between buttons while an arrow is held.
    pub const HOP_EVERY_US: u64 = 130_000;

    /// Microseconds. Letting go of the stick may take this long.
    pub const COAST_REMEMBERS_US: u64 = 90_000;
    /// Notches a second that a page glides on from.
    pub const COAST_FROM: f32 = 9.0;
    /// Share of the speed that it glides on with.
    pub const COAST_SHARE: f32 = 0.9;
    /// Seconds after which about a third of the speed is left.
    pub const COAST_SLOWS: f32 = 0.42;
    /// Notches a second. Slower than this is standing still.
    pub const COAST_ENDS: f32 = 0.6;

    /// Stick travel to the side that belongs to shaking.
    pub const SHAKE_FAR: f32 = 0.6;
    /// Times that the stick changes sides.
    pub const SHAKE_TURNS: u32 = 5;
    /// Microseconds that all of them take at most.
    pub const SHAKE_WITHIN_US: u64 = 1_100_000;

    /// Screen widths a second that a window is moved at full push.
    pub const CARRY_SPEED: f32 = 0.7;

    /// Microseconds between ticks at least, so quick aiming is not one buzz.
    pub const TICK_EVERY_US: u64 = 50_000;

    /// Stick travel, 0 to 1, that says "I am typing with the sticks now".
    pub const STICKS_TAKE_OVER: f32 = 0.35;
    /// Degrees of tilting, with the sticks at rest, that say "I am aiming by
    /// tilting now".
    pub const TILT_TAKES_OVER: f32 = 4.0;
}

/// The pointer locking on to things.
pub mod lock_on {
    /// Stick travel, 0 to 1, that a flick has at least. A worn stick rests
    /// below this.
    pub const FLICK_TILT: f32 = 0.3;
    /// Times its own travel a second that a flick is fast, at least.
    pub const FLICK_SPEED: f32 = 12.0;
    /// Microseconds until a flick is let go, for the lightest and for a full
    /// one. A stick that is out for longer is steering.
    pub const FLICK_US: (f32, f32) = (130_000.0, 230_000.0);
    /// Times the distance asked for. Things further away than this are not
    /// meant, so a light flick never goes far.
    pub const FURTHEST: f32 = 2.3;
    /// Screen widths that a flick goes at most when nothing is there.
    pub const STEP: f32 = 0.04;
    /// Share of the furthest point. Back to this means that the stick is being
    /// let go.
    pub const FALLS_TO: f32 = 0.72;
    /// Stick travel that counts as the rim.
    pub const RIM: f32 = 0.96;
    /// Microseconds after a flick in which the stick may swing back past the
    /// middle.
    pub const ECHO_US: u64 = 160_000;
    /// How far such a swing goes at most.
    pub const ECHO: f32 = 0.45;
    /// Microseconds over which the speed of the stick is measured. A single
    /// reading is too short: its steps are coarse.
    pub const SPEED_OVER_US: u64 = 7_000;

    /// How much less a thing off to the side counts than one straight ahead,
    /// when the arrows go from button to button.
    pub const HOP_ACROSS: f32 = 2.2;
    /// Microseconds after such a step in which the arrows are no keys.
    pub const HOPPED_US: u64 = 600_000;

    /// Share of the speed at the start of a push.
    pub const STARTS_AT: f32 = 0.2;
    /// Microseconds until all of it is there.
    pub const STARTS_US: f32 = 160_000.0;
    /// Stick travel that is at the rim. Held there, the pointer gets faster.
    pub const HELD_AT_RIM: f32 = 0.93;
    /// Times the usual speed, after a while at the rim.
    pub const HURRY: f32 = 1.9;
    /// Microseconds at the rim before it gets faster.
    pub const HURRY_AFTER_US: f32 = 250_000.0;
    /// Microseconds from there until it is at its fastest.
    pub const HURRY_US: f32 = 600_000.0;

    /// Stick travel a second of a slow push, and of the fastest one that still
    /// means a jump.
    pub const SPEEDS: (f32, f32) = (9.0, 62.0);
    /// Stick travel of the lightest and of the fullest jump.
    pub const TILTS: (f32, f32) = (0.3, 1.0);
    /// How much the speed says about the distance. The rest is said by how far
    /// the stick is pushed.
    pub const SPEED_SHARE: f32 = 0.5;
    /// Screen widths that the lightest and the hardest push ask for.
    pub const REACH: (f32, f32) = (0.02, 0.45);

    /// Radians. How far off the direction of a flick usually is.
    pub const ANGLE_SPREAD: f32 = 0.13;
    /// Radians. Further off than this is not meant.
    pub const ANGLE_LIMIT: f32 = 0.85;
    /// How far off the distance usually is, as a power of e: 0.42 is about a
    /// third too short or half too long.
    pub const REACH_SPREAD: f32 = 0.42;
    /// The part of a thing somebody looks at is this share of its size away
    /// from its middle, usually.
    pub const PART: f32 = 0.15;
    /// Pixels added to distances, so that near things are not told apart by a
    /// hair.
    pub const NEAR: f32 = 24.0;
    /// What it costs to be out of the window in front.
    pub const BEHIND_COSTS: f32 = 0.5;
    /// What it costs to be a whole page or list, and not a thing on it.
    pub const SCROLL_COSTS: f32 = 1.6;
    /// Pixels, before enlarging. Smaller things are aimed at less often.
    pub const USUAL_SIZE: f32 = 26.0;
    /// What it costs to be half of that size.
    pub const SMALL_COSTS: f32 = 0.35;
    /// What it costs to have been landed on and left a moment ago.
    pub const PASSED_COSTS: f32 = 2.0;
    /// How much of what habit says counts. One would be right for somebody
    /// whose clicks do not depend on each other at all.
    pub const HABIT: f32 = 0.8;

    /// Microseconds the pointer glides to its target. Seen, not waited for.
    pub const GLIDE_US: u64 = 80_000;
    /// Screen widths, with all magnet there is. Coming to rest this close to
    /// something takes the last bit by itself.
    pub const SETTLE_WITHIN: f32 = 0.014;
    /// Microseconds of rest before that.
    pub const SETTLE_AFTER_US: u64 = 110_000;
    /// Share of the speed that things take away, with all magnet there is.
    pub const DRAG: f32 = 0.9;
    /// Microseconds for which the frame shows where a flick went.
    pub const SHOWN_US: u64 = 650_000;
    /// Targets wider than this many times their height are aimed at beside
    /// the pointer instead of in their middle.
    pub const WIDE: f32 = 4.0;
    /// Shares of the screen. Larger things do not hold the pointer.
    pub const HOLDS_UP_TO: f32 = 0.3;

    /// How much faster than this person's fast pushes a very fast flick is, the
    /// kind that opens the windows or the taskbar.
    pub const SWIPE_TIMES: f32 = 1.05;
    /// Stick travel a second. Whatever was learned, it is between these.
    pub const SWIPE_SPEEDS: (f32, f32) = (36.0, 110.0);
    /// Cosine of 16 degrees. Such a flick has to be this straight.
    pub const SWIPE_STRAIGHT: f32 = 0.961;
}

/// Learning what somebody means.
pub mod habits {
    /// Microseconds between flicks and the click that belong together.
    pub const TOGETHER_US: u64 = 2_000_000;
    /// How much one click changes what is known about the person's pushes.
    pub const LEARNS: f32 = 0.08;
    /// The first flicks count more. This many flicks weigh as much as what is
    /// usual for everybody.
    pub const LEARNS_FIRST: f32 = 2.0;
    /// The most that distances are corrected, as a power of e: 0.9 is two and
    /// a half times.
    pub const GAIN_MOST: f32 = 0.9;
    /// The same for the difference between light and hard pushes.
    pub const SPAN_MOST: f32 = 1.5;
    /// Radians. The most that directions are corrected.
    pub const TURN_MOST: f32 = 0.25;
    /// Radians. A click further off says nothing about the flick.
    pub const TURN_COUNTS: f32 = 0.6;
    /// Stick travel a second of a fast push, before anything is known.
    pub const FAST_PUSH: f32 = 46.0;
    /// Share of the pushes to the rim that are slower than what counts as this
    /// person's fast push.
    pub const FAST_SHARE: f32 = 0.88;
    /// How much of the way one push changes that.
    pub const FAST_LEARNS: f32 = 0.05;
    /// Microseconds. Leaving a row this soon means that it opened by mistake.
    pub const MISTAKE_US: u64 = 1_500_000;
    /// How many clicks weigh as much as what was thought before, for each way
    /// to guess what comes next: the part of the screen, the thing itself, and
    /// what came after the click two before the last, the one before the last,
    /// another program, the last click, and the last two together.
    pub const NEEDS: [f32; 7] = [80.0, 8.0, 9.0, 3.0, 3.0, 2.0, 3.0];
    /// How sure a guess about the next click is before it is shown, from 0 to 1.
    pub const SHOWN_FROM: f32 = 0.55;
    /// The same to go on showing it, so that it does not come and go.
    pub const SHOWN_UNTIL: f32 = 0.4;
    /// Guesses are shown while at least this share of the sure ones was right.
    /// At first it takes one that was right.
    pub const RIGHT_LEAST: f32 = 0.6;
    /// That share before there were any.
    pub const RIGHT_AT_FIRST: f32 = 0.55;
    /// How much of it each one is.
    pub const RIGHT_LEARNS: f32 = 0.15;
    /// What is left of older clicks in a program after each new one.
    pub const FADES: f32 = 0.985;
    /// The same for things that were not on the screen, and for steps from
    /// other things.
    pub const FADES_AWAY: f32 = 0.998;
    /// The same for what comes after one certain thing.
    pub const NEXT_FADES: f32 = 0.93;
    /// How much less likely a thing gets with each time that a flick went
    /// there and was not meant to, as a power of e.
    pub const NOT: f32 = 0.7;
    /// The most times that this counts.
    pub const NOT_MOST: f32 = 4.0;
    /// How much of what things look like counts, and the most it can say.
    pub const USUAL: f32 = 0.35;
    /// See [`USUAL`].
    pub const USUAL_MOST: f32 = 3.0;
    /// How much one click says about how shaky a hand is.
    pub const SPREAD_LEARNS: f32 = 0.08;
    /// Times the usual shakiness: the steadiest and the shakiest hand.
    pub const SPREADS: (f32, f32) = (0.45, 1.8);
    /// Days that are kept.
    pub const DAYS: usize = 14;
    /// Clicks after which half of the guessing rests on them.
    pub const KNOWN_AT: f32 = 20.0;
    /// Microseconds. Going on from a thing sooner than this without a click
    /// means that it was not the one.
    pub const NOT_THIS_US: u64 = 700_000;
    /// Programs remembered at most.
    pub const PROGRAMS: usize = 60;
    /// Things remembered in each at most.
    pub const THINGS: usize = 250;
    /// Steps from one thing to the next, remembered in each at most.
    pub const STEPS: usize = 400;
    /// The number that version 1.0 gave to the app's own window.
    pub const OWN_BEFORE: u64 = 0xCBF2_9CE4_8422_2325;
}

/// Sending to Windows.
pub mod sending {
    /// What Windows calls one notch of the wheel.
    pub const NOTCH: f32 = 120.0;
    /// The wheel is sent in quarter notches: smooth in new programs, and old
    /// ones still add them up.
    pub const WHEEL_STEP: f32 = 30.0;
}

/// Watching over the app from a second process.
pub mod guarding {
    /// Milliseconds between signs of life.
    pub const BEAT_MS: u64 = 200;
    /// Milliseconds without one until held keys are let go.
    pub const SILENCE_MS: u64 = 1_000;
    /// So many silences in a row mean that the app hangs for good. Long,
    /// because opening a controller over Bluetooth can take seconds.
    pub const HANGS_AFTER: u32 = 20;
    /// Seconds. An app that crashes sooner than this after a restart is not
    /// started again.
    pub const RAN_WELL_S: u64 = 60;
}

/// Looking for things to point at.
pub mod looking {
    /// While the real mouse teaches, it asks for a look no more often than
    /// this.
    pub const MOUSE_LOOK_EVERY_US: u64 = 700_000;

    /// Microseconds after a click, or another window coming to the front,
    /// before looking again. Menus and pages need a moment to appear.
    pub const AFTER_CHANGE_US: u64 = 120_000;
    /// Microseconds after the last bit of scrolling.
    pub const AFTER_SCROLL_US: u64 = 150_000;
    /// Microseconds between looks while the controller is in use, for things
    /// that change by themselves. The next step is taken each time a look
    /// finds what the one before found.
    pub const EVERY_US: [u64; 2] = [700_000, 1_500_000];
    /// Microseconds without a touch after which looking stops.
    pub const RESTS_AFTER_US: u64 = 3_000_000;
    /// After a look that took this long, the pause is at least twice as long,
    /// so looking never takes more than a third of one processor.
    pub const PAUSE_SHARE: u32 = 2;
    /// Windows looked into at most, from the front to the back.
    pub const WINDOWS: usize = 6;
    /// Milliseconds. No new window is started on after this.
    pub const LONGEST_MS: u64 = 600;
    /// Milliseconds a program may take to answer. Slower ones are skipped.
    pub const ANSWER_MS: u32 = 1_200;
    /// Pixels. Smaller things are decoration or damaged.
    pub const SMALLEST: f32 = 5.0;
    /// Things kept at most.
    pub const MOST: usize = 3_000;
}

/// What the person feels in the hands.
pub mod feeling {
    /// Strength of a tick on the small, fast motor; 65535 is the most.
    pub const TICK_FAST: u16 = 0x5000;
    /// Milliseconds a tick lasts. Shorter ones end before the motor turns.
    pub const TICK_MS: u32 = 24;
    /// Strength of a buzz on the large, slow motor.
    pub const BUZZ_SLOW: u16 = 0x7000;
    /// Strength of a buzz on the small motor.
    pub const BUZZ_FAST: u16 = 0x3000;
    /// Milliseconds a buzz lasts.
    pub const BUZZ_MS: u32 = 140;
    /// Red, green and blue of a DualShock 4 that nobody gave a colour, the
    /// same blue as on a PlayStation.
    pub const USUAL_LIGHT: [u8; 3] = [0, 0, 64];
}

/// Typing what is said, on this PC.
pub mod hearing {
    /// Microseconds during which "scratch that" takes back what was dictated.
    /// Longer ago, and the person may have typed on by hand.
    pub const SCRATCH_WITHIN_US: u64 = 60_000_000;
    /// Seconds after which listening stops by itself.
    pub const LONGEST_S: u64 = 60;
    /// Seconds without use after which the model leaves memory again.
    pub const KEEP_MODEL_S: u64 = 300;
    /// Loudness, 0 to 1 (root of the mean square), below which nobody spoke.
    /// A quiet room gives about 0.001, speech near a headset 0.05.
    pub const QUIET: f32 = 0.006;
    /// Loudness below which "Thank you." and the like were most likely made
    /// up by the model.
    pub const FAINT: f32 = 0.018;
    /// Samples that loudness is measured over: 0.1 s at 16 kHz.
    pub const PIECE: usize = 1_600;
    /// Pieces kept before and after the first and the last sound, so that a
    /// soft start of a word is not cut off.
    pub const MARGIN_PIECES: usize = 3;
    /// Processor cores left for everything else.
    pub const SPARE_CORES: usize = 2;
    /// Threads at most; more do not make it faster.
    pub const MOST_THREADS: usize = 8;
    /// The model reads 30 s at once, in 1500 pieces, however short the
    /// sentence. Reading only about what was said is several times faster.
    /// Below this many pieces (15 s) it may begin to repeat itself.
    pub const LEAST_PIECES: usize = 768;
    /// Pieces read beyond the end of what was said.
    pub const SPARE_PIECES: usize = 128;
}
