//! The numbers of version 0.3.0.
#![allow(dead_code, missing_docs)]
pub mod lock_on {
    /// Stick travel, 0 to 1, where a push begins. Above the dead zone, so a
    /// worn stick never moves anything by itself.
    pub const PUSH_STARTS: f32 = 0.18;
    /// Stick travel that counts as the rim. A push that got there is judged at
    /// once, because it can't go further.
    pub const RIM: f32 = 0.96;
    /// Stick travel. Falling this far back from the furthest point means the
    /// flick is over.
    pub const FALLS: f32 = 0.05;
    /// Microseconds after which a push is judged as it is. Longer would be
    /// felt as lag.
    pub const JUDGE_AFTER_US: u64 = 90_000;
    /// Microseconds without rising after which a push has settled.
    pub const STALLED_US: u64 = 14_000;
    /// Microseconds over which the speed of the stick is measured. A single
    /// reading is too short: its steps are coarse.
    pub const SPEED_OVER_US: u64 = 7_000;

    /// Stick travel that leaves a button, without and with all stickiness.
    pub const CLEAR_PUSH: (f32, f32) = (0.30, 0.86);
    /// The same for a flick that is over at once. A released stick swings
    /// back past the middle by up to about 0.35, so never below that.
    pub const CLEAR_FLICK: (f32, f32) = (0.40, 0.60);

    /// Stick travel a second of a slow push, and of the fastest one that still
    /// means a jump.
    pub const SPEEDS: (f32, f32) = (9.0, 62.0);
    /// Stick travel of the lightest and of the fullest jump.
    pub const TILTS: (f32, f32) = (0.66, 0.98);
    /// How much the speed says about the distance. The rest is said by how far
    /// the stick is pushed.
    pub const SPEED_SHARE: f32 = 0.55;
    /// Screen widths that the lightest and the hardest push ask for.
    pub const REACH: (f32, f32) = (0.028, 0.72);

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
    /// The most that habit counts. About as much as being one and a half
    /// spreads off.
    pub const HABIT_MOST: f32 = 1.2;

    /// Microseconds. A push that is over sooner was a flick, however light.
    pub const FLICK_US: u64 = 260_000;

    /// Microseconds the pointer glides to its target. Seen, not waited for.
    pub const GLIDE_US: u64 = 80_000;
    /// Microseconds at the rim before the pointer moves freely, without and
    /// with all stickiness.
    pub const FREE_AFTER_US: (f32, f32) = (240_000.0, 650_000.0);
    /// Microseconds until free movement has its full speed.
    pub const FREE_RAMP_US: f32 = 350_000.0;
    /// Stick travel that is at the rim for this.
    pub const HELD_AT_RIM: f32 = 0.9;
    /// Share of the speed left over a button, with all stickiness.
    pub const FRICTION: f32 = 0.35;
    /// Screen widths a second at the largest small push.
    pub const FINE_SPEED: f32 = 0.10;
    /// Microseconds a stick has to be steady before a held push counts as
    /// changed on purpose.
    pub const STEADY_US: u64 = 40_000;
    /// Stick travel that is a change on purpose.
    pub const CHANGED: f32 = 0.11;
    /// Strength that a held stick gains with all its travel. Enough to go from
    /// a near thing to the far side with the last third of it.
    pub const HELD_TILT: f32 = 2.0;
    /// Screen widths, without and with all stickiness. Letting go this close
    /// to something settles on it.
    pub const SETTLE_WITHIN: (f32, f32) = (0.008, 0.028);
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
pub mod habits {
    /// Microseconds between flicks and the click that belong together.
    pub const TOGETHER_US: u64 = 2_000_000;
    /// How much one click changes what is known about the person's pushes.
    pub const LEARNS: f32 = 0.12;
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
    /// Weight of things that are clicked often.
    pub const OFTEN: f32 = 0.35;
    /// Weight of things that are usually clicked after the last one.
    pub const NEXT: f32 = 0.55;
    /// Microseconds. Going on from a thing sooner than this without a click
    /// means that it was not the one.
    pub const NOT_THIS_US: u64 = 700_000;
    /// Programs remembered at most.
    pub const PROGRAMS: usize = 60;
    /// Things remembered in each at most.
    pub const THINGS: usize = 250;
}
