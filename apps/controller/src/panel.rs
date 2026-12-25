//! What the app's window shows, and what a click in it changes. Plain data in
//! and out, so all of it can be tested without a window.

use crate::session::Show;
use crate::settings::{Changes, Choices, SPEEDS};
use crate::troubles::STEAM;
use brain::{Does, Layout, Mode, OffReason, WHEEL};
use model::{Button, Link};
use screen::{
    ButtonNames, Facts, Learned, Notice, ReadyMade, Shown, Slide, Switch, VoiceModel, Want, WayOut,
};

/// Facts from elsewhere that the window shows.
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// Starts with Windows.
    pub auto_start: bool,
    /// About speaking, and what the person can do about it.
    pub speech: (String, Option<WayOut>),
    /// What the app's own voice typing needs.
    pub voice_model: VoiceModel,
    /// The program that was in front before this window.
    pub front: String,
    /// The program whose buttons are shown. `None` for all of them.
    pub chosen: Option<String>,
    /// What is wrong.
    pub notices: Vec<Notice>,
    /// Windows is set to dark.
    pub dark: bool,
    /// Windows is set to less movement.
    pub calm: bool,
    /// Something was typed into the box of the guide.
    pub heard: bool,
    /// When nothing was learned in this run yet.
    pub learned: Learned,
    /// Shared buttons from the clipboard that wait for a yes.
    pub offer: Option<(Choices, Changes)>,
}

/// What the rest of the app has to do after a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The controller on or off.
    OnOff,
    /// The choices have changed. True when they should also be written down.
    Choices(bool),
    /// Starting with Windows, or no longer.
    AutoStart(bool),
    /// Forget what was learned.
    Forget,
    /// Put the buttons on the clipboard.
    Copy,
    /// Read the clipboard, and offer what is there.
    Paste,
    /// Measure the resting controller.
    HoldStill,
    /// Do something about a trouble.
    WayOut(WayOut),
    /// Fetch the voice model, or stop fetching it.
    Download(bool),
}

/// Slices that the switches for single extras use.
const LASER_SLICE: usize = 5;
const CARRY_SLICE: usize = 1;

/// Programs to choose from: the one that was in front last, and those with
/// settings of their own.
fn programs(choices: &Choices, around: &Around) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    if !around.front.is_empty() {
        all.push(around.front.clone());
    }
    all.extend(choices.programs.keys().filter(|name| **name != around.front).cloned());
    if let Some(chosen) = &around.chosen
        && !all.contains(chosen)
    {
        all.push(chosen.clone());
    }
    all
}

fn uses(choices: &Choices, does: Does) -> bool {
    let brain = &choices.usual.brain;
    let on_wheel = brain.wheel && brain.slices.contains(&does);
    on_wheel || brain.layout.each().chain(brain.layout.each_held()).any(|(_, d)| d == does)
}

fn switches(choices: &Choices, around: &Around) -> Vec<Switch> {
    let (all, brain) = (&choices.usual, &choices.usual.brain);
    let every = [
        (Switch::LockOn, brain.lock_on),
        (Switch::Frame, all.frame),
        (Switch::NextMove, brain.next),
        (Switch::Swipes, brain.swipes),
        (Switch::Wheel, brain.wheel),
        (Switch::Gestures, brain.gestures),
        (Switch::Video, all.video),
        (Switch::Hop, brain.hop),
        (Switch::GlideScroll, brain.glide),
        (Switch::FindPointer, brain.find),
        (Switch::Laser, uses(choices, Does::Laser)),
        (Switch::Carry, uses(choices, Does::Carry)),
        (Switch::LearnMouse, all.learn_mouse),
        (Switch::SleepLight, all.sleep_light),
        (Switch::Light, all.light),
        (Switch::Rumble, all.rumble),
        (Switch::Games, all.leave_games_alone),
        (Switch::AutoStart, around.auto_start),
        (Switch::Calm, all.calm),
        (Switch::NoFillers, all.no_fillers),
    ];
    every.into_iter().filter_map(|(switch, on)| on.then_some(switch)).collect()
}

fn slides(choices: &Choices) -> Vec<(Slide, f32, String)> {
    let brain = &choices.usual.brain;
    let times = |slide, value: f32| {
        // 1 is in the middle, so slower and faster have the same room.
        let share = (value / SPEEDS.start()).ln() / (SPEEDS.end() / SPEEDS.start()).ln();
        (slide, share, format!("{}x", (value * 100.0).round() / 100.0))
    };
    vec![
        (Slide::Magnet, brain.magnet, format!("{} %", (brain.magnet * 100.0).round())),
        times(Slide::Reach, brain.reach),
        times(Slide::Swipe, brain.swipe_speed),
        times(Slide::Pointer, brain.pointer_speed),
        times(Slide::Scroll, brain.scroll_speed),
    ]
}

/// Everything for the window.
#[must_use]
pub fn facts(choices: &Choices, now: Option<&Show>, around: &Around) -> Facts {
    let mode = now.map_or(Mode::Off(OffReason::PadLost), |n| n.mode);
    let programs = programs(choices, around);
    let program = around.chosen.as_ref().and_then(|p| programs.iter().position(|name| name == p));
    let whose = around.chosen.as_deref().unwrap_or_default();
    let has_pad = now.is_some_and(|n| n.device.is_some());
    Facts {
        names: now.filter(|_| has_pad).map_or(ButtonNames(model::PadFamily::DualShock4), |n| n.names),
        pad: now.map(pad_of).unwrap_or_default(),
        on: !matches!(mode, Mode::Off(_)),
        why_off: match mode {
            Mode::Off(OffReason::Game) => Some("Left to the game in front."),
            Mode::Off(OffReason::PadLost) => Some("Waiting for a controller."),
            Mode::Off(OffReason::Locked) => Some("The PC is locked."),
            Mode::Off(OffReason::Person)
            | Mode::Moving
            | Mode::Typing
            | Mode::Quick
            | Mode::Writing { .. }
            | Mode::Picking(_)
            | Mode::Carrying
            | Mode::Menu => None,
        },
        layout: choices.within(whose, false).brain.layout.each().collect(),
        holds: choices.within(whose, false).brain.layout.each_held().collect(),
        wheel: choices.usual.brain.slices,
        shortcuts: (0..choices.opens.len()).map(|i| choices.shortcut(i)).collect(),
        programs: programs.iter().map(|name| pretty(name)).collect(),
        program,
        has_own: choices.programs.contains_key(whose),
        switches: switches(choices, around),
        slides: slides(choices),
        learned: now.and_then(|n| n.learned.clone()).unwrap_or_else(|| around.learned.clone()),
        speech: around.speech.0.clone(),
        speech_needs: around.speech.1,
        offer: around.offer.as_ref().map(|(_, changes)| (changes.in_words(), changes.differ != [0; 4])),
        speak: speak_button(choices),
        speaking: matches!(mode, Mode::Writing { listening: true }),
        speak_here: choices.usual.brain.own_voice,
        voice_model: around.voice_model,
        heard: around.heard,
        look: choices.usual.look,
        dark: around.dark,
        calm: around.calm,
        notices: around.notices.clone(),
        first_time: !choices.usual.guide_seen,
        version: concat!("Version ", env!("CARGO_PKG_VERSION")),
    }
}

/// Changes what a click in the window asks for.
pub fn apply(want: Want, choices: &mut Choices, around: &mut Around) -> Option<Wanted> {
    match want {
        Want::OnOff => return Some(Wanted::OnOff),
        Want::Switch(Switch::AutoStart, on) => return Some(Wanted::AutoStart(on)),
        Want::Switch(switch, on) => flip(switch, on, choices),
        Want::Slide(slide, share, done) => {
            set_slide(slide, share, choices);
            return Some(Wanted::Choices(done));
        }
        Want::Button(button, does) => choices.set_button(around.chosen.as_deref(), button, does),
        Want::Hold(button, does) => choices.set_hold(around.chosen.as_deref(), button, does),
        Want::Wheel(slice, does) => choices.set_slice(slice, does),
        Want::UsualWheel => choices.usual.brain.slices = WHEEL,
        Want::Program(which) => {
            around.chosen = which.and_then(|i| programs(choices, around).get(i).cloned());
            return None;
        }
        Want::ReadyMade(kind) => {
            let layout = match kind {
                ReadyMade::Browser => Layout::for_browsing(),
                ReadyMade::Reading => Layout::for_reading(),
                ReadyMade::Slides => Layout::for_slides(),
                ReadyMade::Video => Layout::default().for_video(),
                // In one program, as usual means as everywhere else.
                ReadyMade::Usual if around.chosen.is_some() => choices.usual.brain.layout,
                ReadyMade::Usual => Layout::default(),
            };
            for (button, does) in layout.each() {
                choices.set_button(around.chosen.as_deref(), button, does);
            }
            // "As usual" also takes away, or gives back, the second jobs.
            if kind == ReadyMade::Usual {
                let usual =
                    if around.chosen.is_some() { choices.usual.brain.layout } else { Layout::default() };
                for (button, does) in usual.each_held() {
                    choices.set_hold(around.chosen.as_deref(), button, does);
                }
            }
        }
        Want::Look(look) => choices.usual.look = look,
        Want::Forget => return Some(Wanted::Forget),
        Want::CopyButtons => return Some(Wanted::Copy),
        Want::PasteButtons => {
            around.offer = None;
            return Some(Wanted::Paste);
        }
        Want::UseButtons => {
            let text = around.offer.take().map(|(theirs, _)| theirs.share_text())?;
            (*choices, _) = choices.with_shared(&text);
        }
        Want::SpeakHere(here) => choices.usual.brain.own_voice = here,
        Want::Download => return Some(Wanted::Download(true)),
        Want::StopDownload => return Some(Wanted::Download(false)),
        Want::HoldStill => return Some(Wanted::HoldStill),
        Want::File => return Some(Wanted::WayOut(WayOut::File)),
        Want::WayOut(way) => return Some(Wanted::WayOut(way)),
        Want::PutAway(code) => {
            if code != STEAM {
                return None;
            }
            choices.usual.steam_known = true;
        }
        Want::GuideSeen => choices.usual.guide_seen = true,
    }
    Some(Wanted::Choices(true))
}

fn flip(switch: Switch, on: bool, choices: &mut Choices) {
    let slice = |choices: &mut Choices, place: usize, does: Does| {
        if on {
            choices.usual.brain.wheel = true;
            if !choices.usual.brain.slices.contains(&does) {
                choices.set_slice(place, does);
            }
            return;
        }
        // Away from wherever it is.
        for (slice, usual) in WHEEL.into_iter().enumerate() {
            if choices.usual.brain.slices.get(slice) == Some(&does) {
                choices.set_slice(slice, usual);
            }
        }
        for (button, usual) in Layout::default().each() {
            if choices.usual.brain.layout.of(button) == does {
                choices.set_button(None, button, usual);
            }
            if choices.usual.brain.layout.held(button) == does {
                choices.set_hold(None, button, Does::Nothing);
            }
        }
    };
    if switch == Switch::Laser {
        return slice(choices, LASER_SLICE, Does::Laser);
    }
    if switch == Switch::Carry {
        return slice(choices, CARRY_SLICE, Does::Carry);
    }
    let all = &mut choices.usual;
    let place = match switch {
        Switch::LockOn => &mut all.brain.lock_on,
        Switch::Frame => &mut all.frame,
        Switch::NextMove => &mut all.brain.next,
        Switch::Swipes => &mut all.brain.swipes,
        Switch::Wheel => &mut all.brain.wheel,
        Switch::Gestures => &mut all.brain.gestures,
        Switch::Video => &mut all.video,
        Switch::Hop => &mut all.brain.hop,
        Switch::GlideScroll => &mut all.brain.glide,
        Switch::FindPointer => &mut all.brain.find,
        Switch::LearnMouse => &mut all.learn_mouse,
        Switch::SleepLight => &mut all.sleep_light,
        Switch::Light => &mut all.light,
        Switch::Rumble => &mut all.rumble,
        Switch::Games => &mut all.leave_games_alone,
        Switch::Calm => &mut all.calm,
        Switch::NoFillers => &mut all.no_fillers,
        Switch::Laser | Switch::Carry | Switch::AutoStart => return,
    };
    *place = on;
}

fn set_slide(slide: Slide, share: f32, choices: &mut Choices) {
    let times = || {
        let value = SPEEDS.start() * (SPEEDS.end() / SPEEDS.start()).powf(share.clamp(0.0, 1.0));
        // The usual value is easy to find again.
        let value = if (0.95..=1.05).contains(&value) { 1.0 } else { (value * 20.0).round() / 20.0 };
        value.clamp(*SPEEDS.start(), *SPEEDS.end())
    };
    let brain = &mut choices.usual.brain;
    match slide {
        Slide::Magnet => brain.magnet = (share.clamp(0.0, 1.0) * 100.0).round() / 100.0,
        Slide::Reach => brain.reach = times(),
        Slide::Swipe => brain.swipe_speed = times(),
        Slide::Pointer => brain.pointer_speed = times(),
        Slide::Scroll => brain.scroll_speed = times(),
    }
}

fn pad_of(now: &Show) -> Shown {
    let Some(device) = &now.device else { return Shown::default() };
    let live = now.live.unwrap_or_default();
    Shown {
        name: Some(device.name.clone()),
        wireless: match device.link {
            Link::Cable => Some(false),
            Link::Wireless => Some(true),
            Link::Unknown => None,
        },
        battery: device.battery,
        buttons: live.buttons,
        sticks: live.sticks,
        triggers: live.triggers,
        touches: live.touches,
    }
}

/// `chrome.exe` as people know it.
fn pretty(file: &str) -> String {
    let name = file.strip_suffix(".exe").unwrap_or(file);
    let known = [
        ("msedge", "Edge"),
        ("vlc", "VLC"),
        ("explorer", "File Explorer"),
        ("winword", "Word"),
        ("powerpnt", "PowerPoint"),
        ("code", "VS Code"),
        ("applicationframehost", "Store apps"),
    ];
    if let Some((_, name)) = known.into_iter().find(|(file, _)| *file == name) {
        return name.to_owned();
    }
    let mut letters = name.chars();
    letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).take(18).collect()
}

/// The button that starts speaking, if any does.
#[must_use]
pub fn speak_button(choices: &Choices) -> Option<Button> {
    choices.usual.brain.layout.each().find_map(|(button, does)| (does == Does::Speak).then_some(button))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SWITCHES: [Switch; 19] = [
        Switch::LockOn,
        Switch::Frame,
        Switch::NextMove,
        Switch::Swipes,
        Switch::Wheel,
        Switch::Gestures,
        Switch::Video,
        Switch::Hop,
        Switch::GlideScroll,
        Switch::FindPointer,
        Switch::Laser,
        Switch::Carry,
        Switch::LearnMouse,
        Switch::SleepLight,
        Switch::Light,
        Switch::Rumble,
        Switch::Games,
        Switch::Calm,
        Switch::NoFillers,
    ];

    fn shows(choices: &Choices, switch: Switch) -> bool {
        facts(choices, None, &Around::default()).switches.contains(&switch)
    }

    #[test]
    fn every_switch_goes_on_and_off_and_is_kept_in_the_file() {
        for switch in SWITCHES {
            let mut choices = Choices::default();
            for on in [true, false, true] {
                let wanted = apply(Want::Switch(switch, on), &mut choices, &mut Around::default());
                assert_eq!(wanted, Some(Wanted::Choices(true)));
                assert_eq!(shows(&choices, switch), on, "{switch:?}");
                let (again, wrong) = Choices::from_text(&choices.to_text(), &Choices::default());
                assert_eq!((again, wrong), (choices.clone(), vec![]), "{switch:?}");
            }
        }
    }

    #[test]
    fn at_first_all_extras_are_off() {
        let shown = facts(&Choices::default(), None, &Around::default());
        let calm =
            [Switch::LockOn, Switch::Frame, Switch::NextMove, Switch::Light, Switch::Rumble, Switch::Games];
        assert_eq!(shown.switches, calm);
        assert!(shown.first_time);
    }

    #[test]
    fn only_the_word_about_steam_is_put_away_for_good() {
        let mut choices = Choices::default();
        assert_eq!(apply(Want::PutAway("crashed"), &mut choices, &mut Around::default()), None);
        assert_eq!(choices, Choices::default());
        let wanted = apply(Want::PutAway(STEAM), &mut choices, &mut Around::default());
        assert_eq!((wanted, choices.usual.steam_known), (Some(Wanted::Choices(true)), true));
    }

    #[test]
    fn a_window_or_laser_that_is_switched_off_leaves_the_wheel_as_it_was() {
        let mut choices = Choices::default();
        let mut around = Around::default();
        apply(Want::Switch(Switch::Laser, true), &mut choices, &mut around);
        apply(Want::Switch(Switch::Carry, true), &mut choices, &mut around);
        assert!(choices.usual.brain.wheel, "they need the wheel");
        apply(Want::Button(Button::Top, Does::Laser), &mut choices, &mut around);
        apply(Want::Switch(Switch::Laser, false), &mut choices, &mut around);
        apply(Want::Switch(Switch::Carry, false), &mut choices, &mut around);
        assert_eq!(choices.usual.brain.slices, WHEEL);
        assert_eq!(choices.usual.brain.layout, Layout::default());
    }

    #[test]
    fn the_buttons_of_one_program_are_its_own() {
        let mut choices = Choices::default();
        let mut around = Around { front: "chrome.exe".into(), ..Around::default() };
        assert_eq!(facts(&choices, None, &around).programs, ["Chrome"]);
        apply(Want::Program(Some(0)), &mut choices, &mut around);
        apply(Want::ReadyMade(ReadyMade::Browser), &mut choices, &mut around);
        let shown = facts(&choices, None, &around);
        assert!(shown.has_own && shown.program == Some(0));
        assert!(shown.layout.contains(&(Button::Right, Does::Back)));
        // Another program comes to the front, and the choice stays.
        around.front = "vlc.exe".into();
        assert_eq!(facts(&choices, None, &around).program, Some(1));
        apply(Want::ReadyMade(ReadyMade::Usual), &mut choices, &mut around);
        assert!(choices.programs.is_empty());
        apply(Want::Program(None), &mut choices, &mut around);
        apply(Want::ReadyMade(ReadyMade::Slides), &mut choices, &mut around);
        assert_eq!(choices.usual.brain.layout, Layout::for_slides());
    }

    #[test]
    fn a_slider_goes_all_the_way_and_finds_the_middle_again() {
        let mut choices = Choices::default();
        for slide in [Slide::Magnet, Slide::Reach, Slide::Swipe, Slide::Pointer, Slide::Scroll] {
            for share in [0.0, 0.25, 0.5, 1.0, 7.0, -1.0] {
                apply(Want::Slide(slide, share, true), &mut choices, &mut Around::default());
                let shown = facts(&choices, None, &Around::default());
                let (_, at, _) = shown.slides.iter().find(|(s, ..)| *s == slide).unwrap();
                assert!((at - share.clamp(0.0, 1.0)).abs() < 0.04, "{slide:?} {share}: {at}");
                assert_eq!(
                    Choices::from_text(&choices.to_text(), &Choices::default()).1,
                    Vec::<usize>::new()
                );
            }
        }
        apply(Want::Slide(Slide::Pointer, 0.51, false), &mut choices, &mut Around::default());
        assert_eq!(choices.usual.brain.pointer_speed, 1.0);
    }

    #[test]
    fn programs_have_the_names_that_people_use() {
        for (file, name) in [("chrome.exe", "Chrome"), ("msedge.exe", "Edge"), ("", ""), ("élan.exe", "Élan")]
        {
            assert_eq!(pretty(file), name);
        }
    }
}
