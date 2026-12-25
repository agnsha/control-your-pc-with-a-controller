//! The desktop thread: shows what floats, watches the PC, answers the icon.

use super::{AGAIN, NAME};
use crate::files::Files;
use crate::input::{self, Around, Ending};
use crate::session::{Place, Session, Show, Told};
use crate::settings::Settings;
use brain::{Mode, News, OffReason};
use desktop::{Desktop, Entry, Front, Happening, Layer};
use guard::Heart;
use model::tuning::showing as tune;
use model::{Area, Target, Vec2};
use screen::{Floating, Mood};
use sender::WindowsOutlet;
use std::error::Error;
use std::ffi::OsString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use support::{Guessing, Log, Newest, Source};
use targets::{Finder, Look, WindowsLook};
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
    let (settings, complaint) = files.new_settings().unwrap_or_default();
    let recording = recording_to_play(words)?;

    let mut floating = Floating::new()?;
    floating.icon(ICON, Mood::Off);
    let mut desktop = Desktop::open(&pixels(&floating), NAME)?;
    let off_keys = desktop.claim_off_keys();

    let finder = Finder::start({
        let log = log.clone();
        move || match WindowsLook::new() {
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
    let (tell, told) = channel();

    if words.iter().any(|word| word == AGAIN) {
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
                let around = Around { told, guessing, heart, show: &show, wake: &wake, log };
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

    let shelf =
        Shelf { floating, keyboard: Layer::new()?, sign: Layer::new()?, quick: Layer::new()?, last: None };
    let mut app = App { files, settings, tell, front: Front::default(), shelf, looked: Instant::now() };
    app.run(&mut desktop, &show)?;

    // Hanging up ends the input thread, which lets go of everything.
    drop(app);
    if input.join().is_err() {
        // It never panics out of its thread.
    }
    Ok(())
}

/// `--play FILE` plays a recording instead of reading a controller.
fn recording_to_play(words: &[OsString]) -> Result<Option<Vec<recorder::Entry>>, Box<dyn Error>> {
    let Some(at) = words.iter().position(|word| word == "--play") else { return Ok(None) };
    let file = words.get(at + 1).ok_or("a recording has to come after --play")?;
    Ok(Some(recorder::read(&std::fs::read_to_string(file)?)?))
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
    settings: Settings,
    tell: Sender<Told>,
    front: Front,
    shelf: Shelf,
    looked: Instant,
}

impl App {
    fn run(&mut self, desktop: &mut Desktop, show: &Newest<Show>) -> Result<(), Box<dyn Error>> {
        loop {
            let went_on = match desktop.next(LOOK_EVERY) {
                Happening::Woken => match show.take() {
                    Some(now) => self.shelf.put(now, desktop),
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
                Happening::Quiet => true,
                Happening::Close => return Ok(()),
            };
            if !went_on {
                // Its thread ends the program itself after a crash.
                return Err("the part that reads the controller has stopped".into());
            }
            if self.looked.elapsed() >= LOOK_EVERY {
                self.looked = Instant::now();
                self.look_at_front();
                self.read_settings();
            }
        }
    }

    /// False when nobody listens any more.
    fn tell(&self, told: Told) -> bool {
        self.tell.send(told).is_ok()
    }

    fn look_at_front(&mut self) -> bool {
        // The app's own menu, or no window at all, changes nothing.
        let Some(front) = desktop::front() else { return true };
        let before = std::mem::replace(&mut self.front, front);
        let mut fine = true;
        if front.window != before.window {
            fine &= self.tell(Told::News(News::OtherWindow));
        }
        if front.game != before.game {
            fine &= self.tell(Told::News(News::Game(front.game && self.settings.leave_games_alone)));
        }
        if front.out_of_reach != before.out_of_reach {
            fine &= self.tell(Told::OutOfReach(front.out_of_reach));
        }
        fine
    }

    fn read_settings(&mut self) {
        let Some((settings, complaint)) = self.files.new_settings() else { return };
        self.use_settings(settings);
        let answer =
            complaint.map_or(("New settings are in use.".to_owned(), Mood::Moving), |c| (c, Mood::Warning));
        self.tell(Told::Say(answer.0, answer.1));
    }

    fn use_settings(&mut self, settings: Settings) {
        let before = std::mem::replace(&mut self.settings, settings);
        self.tell(Told::Settings(settings));
        // Only when this very setting changed, so that somebody who switched
        // the controller on in a game keeps it.
        if before.leave_games_alone != settings.leave_games_alone {
            self.tell(Told::News(News::Game(self.front.game && settings.leave_games_alone)));
        }
    }

    /// `None` means that the person wants to quit.
    fn answer_icon(&mut self, desktop: &Desktop) -> Option<bool> {
        let is_on = !matches!(self.shelf.mode(), Mode::Off(OffReason::Person | OffReason::Game));
        let pick = |text: &str, ticked| Entry::Pick { text: text.to_owned(), ticked };
        let entries = [
            Entry::Note(self.shelf.last.as_ref().map_or_else(|| "No controller".into(), |s| s.pad.clone())),
            Entry::Line,
            pick("Switched on", is_on),
            pick("Lock on to buttons", self.settings.brain.lock_on),
            pick("Rumble", self.settings.rumble),
            pick("Leave games alone", self.settings.leave_games_alone),
            Entry::Line,
            pick("Stop a creeping pointer", false),
            pick("What the buttons do", false),
            pick("More settings", false),
            Entry::Line,
            pick("Quit", false),
        ];
        let mut settings = self.settings;
        match desktop.tray.ask(&entries) {
            Some(2) => return Some(self.tell(Told::News(News::OffOrOn))),
            Some(3) => settings.brain.lock_on ^= true,
            Some(4) => settings.rumble ^= true,
            Some(5) => settings.leave_games_alone ^= true,
            Some(7) => return Some(self.tell(Told::HoldStill)),
            Some(8) => desktop::open_file(&self.files.buttons()),
            Some(9) => desktop::open_file(&self.files.settings()),
            Some(11) => return None,
            _ => {}
        }
        if settings != self.settings {
            self.use_settings(settings);
            if let Err(e) = self.files.keep_settings(settings) {
                self.tell(Told::Say(format!("The settings could not be saved: {e}"), Mood::Warning));
            }
        }
        Some(true)
    }
}

/// Everything that floats over other windows.
struct Shelf {
    floating: Floating,
    keyboard: Layer,
    sign: Layer,
    quick: Layer,
    last: Option<Show>,
}

/// Pixels between the edge of the screen and what floats, before enlarging.
const MARGIN: f32 = 24.0;

impl Shelf {
    fn mode(&self) -> Mode {
        self.last.as_ref().map_or(Mode::Off(OffReason::PadLost), |s| s.mode)
    }

    fn put(&mut self, now: Show, desktop: &mut Desktop) -> bool {
        let moved = self.last.as_ref().is_none_or(|l| (l.place, l.at_top) != (now.place, now.at_top));
        if self.last.as_ref().is_none_or(|l| l.mode != now.mode || l.pad != now.pad) {
            let mood = match now.mode {
                Mode::Off(_) => Mood::Off,
                Mode::Moving | Mode::Typing | Mode::Quick => Mood::Moving,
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
                    place(&self.floating, &mut self.keyboard, &now, now.at_top, 0.5);
                }
                None => self.keyboard.hide(),
            }
        }
        if moved || self.last.as_ref().is_none_or(|l| l.sign != now.sign) {
            match &now.sign {
                Some((text, mood)) => {
                    self.floating.sign(text, *mood, now.place.zoom);
                    // Never where the keyboard is.
                    place(&self.floating, &mut self.sign, &now, !now.at_top, 0.5);
                }
                None => self.sign.hide(),
            }
        }
        if moved || self.last.as_ref().is_none_or(|l| l.quick != now.quick) {
            if now.quick {
                self.floating.quick(now.names, now.place.zoom);
                place(&self.floating, &mut self.quick, &now, false, 1.0);
            } else {
                self.quick.hide();
            }
        }
        self.last = Some(now);
        true
    }
}

/// Shows the picture at the top or bottom of the screen. `across` goes from
/// 0 at the left to 1 at the right.
fn place(floating: &Floating, layer: &mut Layer, now: &Show, top: bool, across: f32) {
    let (width, height) = floating.canvas().size();
    let (free, margin) = (now.place.free, MARGIN * now.place.zoom);
    let room = free.size().x - 2.0 * margin - width as f32;
    let y = if top { free.min.y + margin } else { free.max.y - margin - height as f32 };
    let at = Vec2::new(free.min.x + margin + room * across, y);
    if layer.show(at, width, height, |to| floating.canvas().copy_see_through(to)).is_err() {
        // Out of memory for pictures. The controller works without them.
        layer.hide();
    }
}
