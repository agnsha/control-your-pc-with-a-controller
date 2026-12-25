//! The desktop thread: shows what floats, watches the PC, answers the icon.

use super::panel::{Facts, OwnPanel, Wanted, speak_button};
use super::speaking::{ASK_EVERY, Checker, STILL_LISTENS, Speaking, explain};
use super::{AGAIN, NAME, QUIET};
use crate::files::Files;
use crate::input::{self, Around, Ending};
use crate::session::{Place, Session, Show, Told};
use crate::settings::{Choices, Settings};
use brain::{Habits, Mode, News, OffReason, Row};
use desktop::{Desktop, Entry, Front, Happening, Layer, Missing, SettingsPage, Used};
use guard::Heart;
use model::tuning::showing as tune;
use model::{Area, Button, Target, Vec2};
use screen::{Floating, Mood};
use sender::WindowsOutlet;
use std::error::Error;
use std::ffi::OsString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use support::{Guessing, Log, Newest, Source};
use targets::{Finder, Look, OwnWindow, WindowsLook};
use words::Guesser;

/// How often to look at things that Windows does not tell about.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// What a crashed program ends with. Not 0 or 1, which mean "on purpose".
const CRASHED: i32 = 101;

/// Runs the app until the person quits it.
pub fn run(words: &[OsString]) -> Result<(), Box<dyn Error>> {
    let mut files = Files::in_usual_place(desktop::documents())?;
    support::write_crash_reports_to(files.crash_report(), env!("CARGO_PKG_VERSION"));
    let log = Log::open(&files.log()).ok();
    if let Some(log) = &log {
        log.add(&format!("started, version {}", env!("CARGO_PKG_VERSION")));
    }
    let (choices, complaint) = files.new_settings().unwrap_or_default();
    let settings = choices.usual;
    let recording = recording_to_play(words)?;

    let mut floating = Floating::new()?;
    floating.icon(ICON, Mood::Off);
    let icon = pixels(&floating);
    let mut desktop = Desktop::open(&icon, NAME)?;
    let own = Arc::new(OwnWindow::default());
    let panel = OwnPanel::new(NAME, &icon, Arc::clone(&own))?;
    let off_keys = desktop.claim_off_keys();

    let finder = Finder::start({
        let log = log.clone();
        move || match WindowsLook::new(own) {
            Ok(eyes) => Some(Watched { eyes, log, looks: 0 }),
            Err(e) => {
                if let Some(log) = log {
                    log.add(&format!("this PC does not tell what is on the screen: {e}"));
                }
                None
            }
        }
    })?;
    let guessing = Guessing::start(Guesser::english()?)?;
    let heart = Heart::start(std::io::stdout())?;
    let show = Arc::new(Newest::new());
    let learned = Arc::new(Newest::new());
    let (tell, told) = channel();

    let habits = files.habits();
    let knows = !habits.is_empty();
    tell.send(Told::Habits(Box::new(habits)))?;
    let has = |wanted: &str| words.iter().any(|word| word == wanted);
    let with_window = !has(QUIET) && !has(AGAIN);
    if has(AGAIN) {
        tell.send(Told::Say("The app had a problem and was started again.".into(), Mood::Warning))?;
    }
    if let Some(complaint) = complaint {
        tell.send(Told::Say(complaint, Mood::Warning))?;
    }
    let running = desktop::running_programs();
    if let Some(advice) = desktop::meddler(running.iter().map(String::as_str)) {
        tell.send(Told::Say(advice.into(), Mood::Warning))?;
    }
    if !off_keys {
        let sorry =
            "Another program uses Ctrl, Alt, Shift and P, so only the controller can switch this off.";
        tell.send(Told::Say(sorry.into(), Mood::Warning))?;
    }

    let input = std::thread::Builder::new().name("input".into()).spawn({
        let (show, waker, board) = (Arc::clone(&show), desktop.waker(), Arc::clone(finder.board()));
        let learned = Arc::clone(&learned);
        move || {
            let ran = catch_unwind(AssertUnwindSafe(|| {
                let mut session = Session::new(WindowsOutlet::default(), settings, board, place_of);
                let source = Source::open(recording).unwrap_or_else(|e| {
                    if let Some(log) = &log {
                        log.add(&e.to_string());
                    }
                    session.take(Told::Say(format!("Sorry, {e}."), Mood::Warning), 0);
                    Source::nothing()
                });
                let wake = || waker.wake();
                let around =
                    Around { told, guessing, heart, show: &show, learned: &learned, wake: &wake, log };
                input::run(session, source, around)
            }));
            if ran.as_ref().is_ok_and(|ending| *ending == Ending::GuardIsGone) {
                std::process::exit(0);
            }
            if ran.is_err() {
                // The session is gone, and it let go of every key. The guard
                // starts the app again.
                std::process::exit(CRASHED);
            }
        }
    })?;

    let shelf = Shelf {
        floating,
        keyboard: Layer::new()?,
        sign: Layer::new()?,
        quick: Layer::new()?,
        bar: Layer::new()?,
        frame: Layer::new()?,
        framed: None,
        barred: None,
        last: None,
    };
    let mut app = App {
        files,
        choices,
        in_use: settings,
        tell,
        front: Front::default(),
        shelf,
        looked: Instant::now(),
        panel,
        facts: Facts { auto_start: desktop::starts_with_windows(), learned: knows, ..Facts::default() },
        missing: None,
        checker: Checker::start()?,
        speaking: Speaking::default(),
        listens: None,
        said_where: false,
    };
    app.tell_about_speech();
    // Before the app's own window is in front.
    app.look_at_front();
    if with_window {
        app.open_panel();
    }
    let ended = app.run(&mut desktop, &show, &learned);
    // Hanging up ends the input thread, which lets go of everything.
    let files = Some(app.files.clone());
    drop(app);
    if input.join().is_err() {
        // It never panics out of its thread.
    }
    // The last things it learned come with its end.
    if let (Some(habits), Some(files)) = (learned.take(), files) {
        keep(&files, &habits);
    }
    ended
}

/// `--play FILE` plays a recording instead of reading a controller.
fn recording_to_play(words: &[OsString]) -> Result<Option<Vec<recorder::Entry>>, Box<dyn Error>> {
    let Some(at) = words.iter().position(|word| word == "--play") else { return Ok(None) };
    let file = words.get(at + 1).ok_or("a recording has to come after --play")?;
    Ok(Some(recorder::read(&std::fs::read_to_string(file)?)?))
}

fn keep(files: &Files, habits: &Habits) {
    if files.keep_habits(habits).is_err() {
        // It is learned again next time.
    }
}

fn place_of(at: Vec2) -> Option<Place> {
    desktop::screen_at(at).map(|s| Place { all: s.all, free: s.free, zoom: s.zoom })
}

/// Notes how long looking takes and how much it finds, to find out later why
/// the pointer does not lock on somewhere.
struct Watched {
    eyes: WindowsLook,
    log: Option<Log>,
    looks: u32,
}

impl Look for Watched {
    fn look(&mut self, screen: Area) -> Vec<Target> {
        let began = Instant::now();
        let found = self.eyes.look(screen);
        self.looks += 1;
        // The first ones, and then now and then.
        if let Some(log) = &self.log
            && (self.looks <= 20 || self.looks.is_multiple_of(200))
        {
            let (ms, trouble) = (began.elapsed().as_millis(), self.eyes.trouble().unwrap_or_default());
            log.add(&format!("look {}: {} things in {ms} ms {trouble}", self.looks, found.len()));
        }
        found
    }
}

/// Pixels of the icon near the clock.
const ICON: u32 = 32;

fn pixels(floating: &Floating) -> Vec<u32> {
    let (width, height) = floating.canvas().size();
    let mut pixels = vec![0; width as usize * height as usize];
    floating.canvas().copy_see_through(&mut pixels);
    pixels
}

struct App {
    files: Files,
    choices: Choices,
    /// What the session was told last.
    in_use: Settings,
    tell: Sender<Told>,
    front: Front,
    shelf: Shelf,
    looked: Instant,
    panel: OwnPanel,
    facts: Facts,
    missing: Option<Missing>,
    checker: Checker,
    speaking: Speaking,
    /// What the session thinks about listening. `None` when nobody speaks.
    listens: Option<bool>,
    /// The person knows where the app is when its window is closed.
    said_where: bool,
}

impl App {
    fn run(
        &mut self,
        desktop: &mut Desktop,
        show: &Newest<Show>,
        learned: &Newest<Habits>,
    ) -> Result<(), Box<dyn Error>> {
        loop {
            let patience = match (self.panel.waits(), self.speaking.is_running()) {
                (true, _) => Duration::from_millis(15),
                (false, true) => ASK_EVERY,
                (false, false) => LOOK_EVERY,
            };
            let went_on = match desktop.next(patience) {
                Happening::Woken => match show.take() {
                    Some(now) => {
                        self.follow_speaking(now.mode);
                        self.shelf.put(now, desktop);
                        true
                    }
                    None => true,
                },
                Happening::OtherWindow => self.look_at_front(),
                Happening::Away(away) => self.tell(Told::News(News::Locked(away))),
                Happening::ScreensChanged => self.tell(Told::ScreensChanged),
                Happening::OffKeys => self.tell(Told::News(News::OffOrOn)),
                Happening::IconClicked => match self.answer_icon(desktop) {
                    Some(went_on) => went_on,
                    None => return Ok(()),
                },
                Happening::ShowPanel => self.open_panel(),
                Happening::Panel(used) => self.answer_panel(used),
                Happening::Quiet => true,
                Happening::Close => return Ok(()),
            };
            if !went_on {
                // Its thread ends the program itself after a crash.
                return Err("the part that reads the controller has stopped".into());
            }
            if let Some(listens) = self.speaking.look() {
                if matches!(self.shelf.mode(), Mode::Writing { .. }) {
                    self.listens = Some(listens);
                    self.tell(Told::News(News::Listening(listens)));
                } else if listens {
                    // The bar is closed, but this has to be known.
                    self.tell(Told::Say(STILL_LISTENS.into(), Mood::Warning));
                }
            }
            if self.looked.elapsed() >= LOOK_EVERY {
                self.looked = Instant::now();
                self.look_at_front();
                self.read_settings();
                if self.panel.is_open() {
                    self.checker.ask();
                }
                if let Some(missing) = self.checker.answer() {
                    self.missing = missing;
                }
                self.tell_about_speech();
                if let Some(habits) = learned.take() {
                    self.facts.learned = !habits.is_empty();
                    keep(&self.files, &habits);
                }
            }
            self.shelf.put_bar(&self.speaking, self.missing, &self.choices);
            self.panel.refresh(&self.choices, self.shelf.last.as_ref(), &self.facts);
        }
    }

    /// False when nobody listens any more.
    fn tell(&self, told: Told) -> bool {
        self.tell.send(told).is_ok()
    }

    fn look_at_front(&mut self) -> bool {
        let front = if self.panel.is_in_front() {
            Front { window: self.panel.id(), ..Front::default() }
        } else if let Some(front) = desktop::front() {
            front
        } else {
            // The app's own menu, or no window at all, changes nothing.
            return true;
        };
        let before = std::mem::replace(&mut self.front, front);
        let front = &self.front;
        let mut fine = true;
        if front.window != before.window {
            fine &= self.tell(Told::News(News::OtherWindow));
        }
        if front.game != before.game {
            fine &= self.tell(Told::News(News::Game(front.game && self.choices.usual.leave_games_alone)));
        }
        if front.out_of_reach != before.out_of_reach {
            fine &= self.tell(Told::OutOfReach(front.out_of_reach));
        }
        if front.program != before.program {
            fine &= self.tell(Told::Program(number_for(&front.program)));
            // Windows' own parts have no buttons worth changing.
            let shell = ["", "searchhost.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe"];
            if !shell.contains(&front.program.as_str()) {
                self.facts.program.clone_from(&front.program);
            }
        }
        fine & self.use_choices()
    }

    fn read_settings(&mut self) {
        let Some((choices, complaint)) = self.files.new_settings() else { return };
        self.choices = choices;
        self.use_choices();
        let answer =
            complaint.map_or(("New settings are in use.".to_owned(), Mood::Moving), |c| (c, Mood::Warning));
        self.tell(Told::Say(answer.0, answer.1));
    }

    /// Tells the session what counts now, in this program.
    fn use_choices(&mut self) -> bool {
        let video = self.front.fills_screen && desktop::is_video(&self.front.program);
        let settings = self.choices.within(&self.front.program, video);
        if settings == self.in_use {
            return true;
        }
        let before = std::mem::replace(&mut self.in_use, settings);
        let mut fine = self.tell(Told::Settings(settings));
        // Only when this very setting changed, so that somebody who switched
        // the controller on in a game keeps it.
        if before.leave_games_alone != settings.leave_games_alone {
            fine &= self.tell(Told::News(News::Game(self.front.game && settings.leave_games_alone)));
        }
        fine
    }

    fn keep_choices(&mut self) {
        if let Err(e) = self.files.keep_settings(&self.choices) {
            self.tell(Told::Say(format!("The settings could not be saved: {e}"), Mood::Warning));
        }
    }

    fn open_panel(&mut self) -> bool {
        let place = self.shelf.last.as_ref().map(|s| s.place).or_else(|| place_of(Vec2::ZERO));
        if let Some(place) = place {
            self.panel.open(place);
        }
        self.tell(Told::Window(self.panel.is_open()))
    }

    fn answer_panel(&mut self, used: Used) -> bool {
        let wanted = self.panel.used(used, &mut self.choices, &self.facts);
        match wanted {
            None => return self.tell(Told::Window(self.panel.is_open())),
            Some(Wanted::OnOff) => return self.tell(Told::News(News::OffOrOn)),
            Some(Wanted::Choices(keep)) => {
                self.use_choices();
                if keep {
                    self.keep_choices();
                }
            }
            Some(Wanted::AutoStart) => self.change_auto_start(),
            Some(Wanted::Forget) => {
                self.facts.learned = false;
                keep(&self.files, &Habits::default());
                return self.tell(Told::Habits(Box::default()));
            }
            Some(Wanted::HoldStill) => return self.tell(Told::HoldStill),
            Some(Wanted::Speech) => desktop::open_settings(if self.missing == Some(Missing::Permission) {
                SettingsPage::Microphone
            } else {
                SettingsPage::Speech
            }),
            Some(Wanted::File) => desktop::open_file(&self.files.settings()),
            Some(Wanted::Closed) => {
                if !std::mem::replace(&mut self.said_where, true) {
                    let text = "Still running. Its icon is near the clock.";
                    self.tell(Told::Say(text.into(), Mood::Moving));
                }
                return self.tell(Told::Window(false));
            }
        }
        true
    }

    fn change_auto_start(&mut self) {
        let program = std::env::current_exe().ok().filter(|_| !self.facts.auto_start);
        if let Err(e) = desktop::start_with_windows(program.as_deref(), QUIET) {
            self.tell(Told::Say(format!("Windows did not allow that: {e}"), Mood::Warning));
        }
        self.facts.auto_start = desktop::starts_with_windows();
    }

    /// The words about speaking in the window.
    fn tell_about_speech(&mut self) {
        let names = self.shelf.last.as_ref().map(|s| s.names);
        let button = speak_button(&self.choices).map(|b| button_name(names, b));
        self.facts.speech = match (self.missing, button) {
            (Some(missing), _) => (explain(missing).to_owned(), true),
            (None, Some(button)) => (format!("Ready. Click into some text, press {button} and talk."), false),
            (None, None) => ("No button does this now. Choose one on the first page.".to_owned(), false),
        };
    }

    /// Watches whether Windows listens, from when the person asks for it.
    fn follow_speaking(&mut self, mode: Mode) {
        let wants = if let Mode::Writing { listening } = mode { Some(listening) } else { None };
        if wants == self.listens {
            return;
        }
        self.listens = wants;
        if wants == Some(true) {
            self.checker.ask();
        }
        self.speaking.want(wants == Some(true), desktop::who_listens());
    }

    /// `None` means that the person wants to quit.
    fn answer_icon(&mut self, desktop: &Desktop) -> Option<bool> {
        let is_on = !matches!(self.shelf.mode(), Mode::Off(OffReason::Person | OffReason::Game));
        let pick = |text: &str, ticked| Entry::Pick { text: text.to_owned(), ticked };
        let entries = [
            Entry::Note(self.shelf.last.as_ref().map_or_else(|| "No controller".into(), |s| s.pad.clone())),
            Entry::Line,
            pick("Open", false),
            pick("Switched on", is_on),
            Entry::Line,
            pick("Quit", false),
        ];
        match desktop.tray.ask(&entries) {
            Some(2) => Some(self.open_panel()),
            Some(3) => Some(self.tell(Told::News(News::OffOrOn))),
            Some(5) => None,
            _ => Some(true),
        }
    }
}

fn button_name(names: Option<screen::ButtonNames>, button: Button) -> &'static str {
    names.unwrap_or(screen::ButtonNames(model::PadFamily::DualShock4)).of(button)
}

/// A number in place of the name of a program, so that no name is kept with
/// what was learned.
fn number_for(program: &str) -> u64 {
    program
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325, |all, byte| (all ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3))
}

/// Everything that floats over other windows.
struct Shelf {
    floating: Floating,
    keyboard: Layer,
    sign: Layer,
    quick: Layer,
    bar: Layer,
    frame: Layer,
    /// What the frame is around, and what the bar says.
    framed: Option<Area>,
    barred: Option<Bar>,
    last: Option<Show>,
}

/// Words, their colour, buttons with what they do, and where it is shown.
type Bar = (String, Mood, Vec<(&'static str, &'static str)>, Place);

/// Pixels between the frame and what it is around, before enlarging.
const AROUND: f32 = 5.0;

/// Places on the screen, from top to bottom.
const TOP: f32 = 0.0;
const BOTTOM: f32 = 1.0;

/// Pixels between the edge of the screen and what floats, before enlarging.
const MARGIN: f32 = 24.0;

impl Shelf {
    fn mode(&self) -> Mode {
        self.last.as_ref().map_or(Mode::Off(OffReason::PadLost), |s| s.mode)
    }

    fn put(&mut self, now: Show, desktop: &mut Desktop) {
        let moved = self.last.as_ref().is_none_or(|l| (l.place, l.at_top) != (now.place, now.at_top));
        if self.last.as_ref().is_none_or(|l| l.mode != now.mode || l.pad != now.pad) {
            let mood = match now.mode {
                Mode::Off(_) => Mood::Off,
                Mode::Moving | Mode::Typing | Mode::Quick | Mode::Writing { .. } | Mode::Picking(_) => {
                    Mood::Moving
                }
            };
            self.floating.icon(ICON, mood);
            desktop.tray.change(&pixels(&self.floating), &format!("{NAME}: {}", now.pad));
        }
        if moved || self.last.as_ref().is_none_or(|l| l.keyboard != now.keyboard) {
            match &now.keyboard {
                Some(view) => {
                    let screen = now.place.free.size().x;
                    let least = (tune::KEYBOARD_LEAST * now.place.zoom).min(screen);
                    self.floating.keyboard(view, now.names, (screen * tune::KEYBOARD_SHARE).max(least));
                    place(&self.floating, &mut self.keyboard, &now, if now.at_top { TOP } else { BOTTOM });
                }
                None => self.keyboard.hide(),
            }
        }
        let barred = |show: &Show| has_bar(show.mode);
        if moved || self.last.as_ref().is_none_or(|l| l.sign != now.sign || barred(l) != barred(&now)) {
            match &now.sign {
                Some((text, mood)) => {
                    self.floating.sign(text, *mood, now.place.zoom);
                    // Never where the keyboard or the bar is.
                    let top = !now.at_top || has_bar(now.mode);
                    place(&self.floating, &mut self.sign, &now, if top { TOP } else { BOTTOM });
                }
                None => self.sign.hide(),
            }
        }
        if moved || self.last.as_ref().is_none_or(|l| (l.quick, l.slice) != (now.quick, now.slice)) {
            if now.quick {
                self.floating.quick(now.names, now.slice, now.place.zoom);
                place(&self.floating, &mut self.quick, &now, 0.5);
            } else {
                self.quick.hide();
            }
        }
        if self.framed != now.aim {
            self.framed = now.aim;
            self.put_frame(now.aim, now.place);
        }
        self.last = Some(now);
    }

    /// A thin frame around the thing that the pointer goes to.
    fn put_frame(&mut self, aim: Option<Area>, place: Place) {
        let Some(area) = aim else { return self.frame.hide() };
        let around = AROUND * place.zoom;
        let grow = Vec2::new(around, around);
        // Something as large as the screen would only get a line at its edge.
        let area = Area { min: area.min - grow, max: area.max + grow };
        let size = area.size();
        self.floating.frame(size.x, size.y, place.zoom);
        let (width, height) = self.floating.canvas().size();
        let picture = self.floating.canvas();
        if self.frame.show(area.min, width, height, |to| picture.copy_see_through(to)).is_err() {
            self.frame.hide();
        }
    }

    /// The line for speaking and for picking from a row. It stays as long as
    /// they do.
    fn put_bar(&mut self, speaking: &Speaking, missing: Option<Missing>, choices: &Choices) {
        let bar = self.last.as_ref().and_then(|now| {
            let of = |button| now.names.of(button);
            let (text, mood, hints) = match now.mode {
                Mode::Writing { listening } => {
                    let button = speak_button(choices).unwrap_or(Button::Top);
                    let (text, mood) = speaking.says(missing, of(button));
                    let hints = vec![
                        (of(button), if listening { "stop" } else { "speak" }),
                        (of(Button::Left), "erase"),
                        (of(Button::R1), "enter"),
                        (of(Button::Right), "close"),
                    ];
                    (text, mood, hints)
                }
                Mode::Picking(row) => {
                    let text = match row {
                        Row::Windows => "Your open windows",
                        Row::Taskbar => "The taskbar",
                    };
                    let hints = vec![
                        ("Stick or arrows", "choose"),
                        (of(Button::Bottom), "open"),
                        (of(Button::Right), "close"),
                    ];
                    (text.to_owned(), Mood::Quick, hints)
                }
                Mode::Off(_) | Mode::Moving | Mode::Typing | Mode::Quick => return None,
            };
            Some((text, mood, hints, now.place))
        });
        if self.barred == bar {
            return;
        }
        self.barred.clone_from(&bar);
        match (&bar, &self.last) {
            (Some((text, mood, hints, on)), Some(now)) => {
                self.floating.bar(text, *mood, hints, on.zoom);
                place(&self.floating, &mut self.bar, now, BOTTOM);
            }
            _ => self.bar.hide(),
        }
    }
}

/// These modes have a line at the bottom of the screen.
const fn has_bar(mode: Mode) -> bool {
    matches!(mode, Mode::Writing { .. } | Mode::Picking(_))
}

/// Shows the picture in the middle, `down` from the top of the screen at 0 to
/// its bottom at 1.
fn place(floating: &Floating, layer: &mut Layer, now: &Show, down: f32) {
    let (width, height) = floating.canvas().size();
    let (free, margin) = (now.place.free, MARGIN * now.place.zoom);
    let room = free.size() - Vec2::new(width as f32 + 2.0 * margin, height as f32 + 2.0 * margin);
    let at = free.min + Vec2::new(margin + room.x * 0.5, margin + room.y * down);
    if layer.show(at, width, height, |to| floating.canvas().copy_see_through(to)).is_err() {
        // Out of memory for pictures. The controller works without them.
        layer.hide();
    }
}
