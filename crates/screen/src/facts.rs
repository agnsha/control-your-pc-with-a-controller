//! What the window shows, and what a click in it asks for. Plain data: the
//! window decides nothing about the PC.

use crate::ButtonNames;
use brain::Does;
use model::{Button, ButtonSet, Vec2};

/// Settings that are on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)] // The words beside each switch explain it.
pub enum Switch {
    LockOn,
    Frame,
    /// A faint line around what probably comes next.
    NextMove,
    Swipes,
    Wheel,
    Gestures,
    Video,
    Hop,
    GlideScroll,
    FindPointer,
    Laser,
    Carry,
    LearnMouse,
    SleepLight,
    Light,
    Rumble,
    Games,
    AutoStart,
    Calm,
    /// Sounds such as "um" are left out of dictation.
    NoFillers,
}

/// Settings with a slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // The words beside each slider explain it.
pub enum Slide {
    Magnet,
    Reach,
    Swipe,
    Pointer,
    Scroll,
}

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// As Windows is set.
    #[default]
    Auto,
    /// Dark letters on light.
    Light,
    /// Light letters on dark.
    Dark,
}

/// Buttons that fit one kind of program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ReadyMade {
    Browser,
    Reading,
    Slides,
    Video,
    Usual,
}

/// The controller in the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// Its name, or `None` when there is no controller.
    pub name: Option<String>,
    /// Without a cable, when that is known.
    pub wireless: Option<bool>,
    /// Percent, and whether it is charging.
    pub battery: Option<(u8, bool)>,
    /// Buttons that are down.
    pub buttons: ButtonSet,
    /// The left and right stick.
    pub sticks: [Vec2; 2],
    /// The left and right trigger, 0 to 1.
    pub triggers: [f32; 2],
    /// Fingers on the touchpad.
    pub touches: [Option<Vec2>; 2],
}

/// Something that does not work, and the way out of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notice {
    /// Tells it from others, so that it can be put away.
    pub code: &'static str,
    /// What is wrong, in a few words.
    pub title: &'static str,
    /// What to do.
    pub says: &'static str,
    /// What the button beside it says and does.
    pub way_out: Option<(&'static str, WayOut)>,
}

/// What a button on a notice can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WayOut {
    /// Windows' settings for Bluetooth.
    Bluetooth,
    /// Windows' settings for speaking.
    Speech,
    /// Windows' settings for the microphone.
    Microphone,
    /// The app's settings file.
    File,
    /// The folder with the app's files.
    Folder,
    /// The usual settings again.
    UsualSettings,
    /// Tries again.
    Again,
}

/// What was learned about the person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Learned {
    /// From 0, a stranger, to 1.
    pub known: f32,
    /// For each of the last days, how many things were jumped to, and how
    /// many of them the first jump reached. The oldest first.
    pub days: Vec<(u32, u32)>,
    /// The same for practice, since the app was started.
    pub practice: (u32, u32),
}

/// The model that the app's own voice typing needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceModel {
    /// Not on this PC yet.
    #[default]
    Missing,
    /// Being downloaded, in percent.
    Arriving(u8),
    /// On this PC.
    There,
}

/// Everything the window shows.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // They are plain facts.
pub struct Facts {
    /// What the buttons are called.
    pub names: ButtonNames,
    /// The controller.
    pub pad: Shown,
    /// The controller moves the pointer now.
    pub on: bool,
    /// Why it does not, when the person did not switch it off.
    pub why_off: Option<&'static str>,
    /// What the buttons do, for the program chosen below.
    pub layout: Vec<(Button, Does)>,
    /// What they do when held. `Nothing` for no second job.
    pub holds: Vec<(Button, Does)>,
    /// The slices of the quick wheel, clockwise from the top.
    pub wheel: [Does; 8],
    /// What the eight own shortcuts do, in words.
    pub shortcuts: Vec<String>,
    /// Programs to choose from.
    pub programs: Vec<String>,
    /// The chosen one.
    pub program: Option<usize>,
    /// The chosen one has buttons of its own.
    pub has_own: bool,
    /// Switches that are on.
    pub switches: Vec<Switch>,
    /// Places of the sliders, 0 to 1, and what they say.
    pub slides: Vec<(Slide, f32, String)>,
    /// What there is to say about learning.
    pub learned: Learned,
    /// Whether speaking works on this PC, in words.
    pub speech: String,
    /// It does not, and something can be done.
    pub speech_needs: Option<WayOut>,
    /// The button that starts speaking.
    pub speak: Option<Button>,
    /// Shared buttons that wait: what they would change, in words, and whether
    /// there is anything to use.
    pub offer: Option<(String, bool)>,
    /// What the person says is being heard at the moment.
    pub speaking: bool,
    /// The app types it itself, not Windows.
    pub speak_here: bool,
    /// What that needs.
    pub voice_model: VoiceModel,
    /// Something was typed into the box of the guide.
    pub heard: bool,
    /// Light or dark, as chosen.
    pub look: Look,
    /// Windows is set to dark.
    pub dark: bool,
    /// Windows is set to show less movement.
    pub calm: bool,
    /// What does not work at the moment, the worst first.
    pub notices: Vec<Notice>,
    /// The guide has not been seen yet.
    pub first_time: bool,
    /// Which version this is.
    pub version: &'static str,
}

/// What the person wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    /// The controller on or off.
    OnOff,
    /// Changes a setting.
    Switch(Switch, bool),
    /// Moves a slider, from 0 to 1. True when it was let go.
    Slide(Slide, f32, bool),
    /// Gives a button something to do.
    Button(Button, Does),
    /// Gives a button a second job for when it is held, or `Nothing`.
    Hold(Button, Does),
    /// Puts something on the quick wheel.
    Wheel(usize, Does),
    /// The usual quick wheel.
    UsualWheel,
    /// Shows the buttons for one of the programs, or for all of them.
    Program(Option<usize>),
    /// Buttons that fit a kind of program, for the one that is chosen.
    ReadyMade(ReadyMade),
    /// Light or dark.
    Look(Look),
    /// Forgets what was learned.
    Forget,
    /// Speak with this PC (true) or with Windows.
    SpeakHere(bool),
    /// Fetches the voice model.
    Download,
    /// Stops fetching it.
    StopDownload,
    /// Measures the resting controller.
    HoldStill,
    /// Puts the buttons on the clipboard, to give to somebody.
    CopyButtons,
    /// Reads shared buttons from the clipboard.
    PasteButtons,
    /// Uses the shared buttons that were read.
    UseButtons,
    /// Opens the settings file.
    File,
    /// Does something about a notice.
    WayOut(WayOut),
    /// The notice with this code was read and put away.
    PutAway(&'static str),
    /// The guide was seen to its end, or left.
    GuideSeen,
}
