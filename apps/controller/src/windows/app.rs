//! The desktop thread: shows what floats, watches the PC, answers the icon.

use super::own_voice::OwnVoice;
use super::panel::OwnPanel;
use super::shelf::Shelf;
use super::speaking::{ASK_EVERY, Checker, Speaking, trouble};
use super::{AGAIN, NAME, QUIET};
use crate::files::Files;
use crate::input::{self, Ending};
use crate::menu::{Counts, Menu};
use crate::panel::{self, Around, Wanted, speak_button};
use crate::session::{Place, Session, Show, Told, Wish, learned as so_far};
use crate::settings::{Choices, Open, Settings, may_open};
use crate::troubles::{Trouble, Troubles, signs};
use brain::{Habits, Meant, Mode, News, OffReason, command_hint, understand};
use desktop::{Desktop, Entry, Front, Happening, Missing, Reader, SettingsPage, Used};
use guard::{FRESH, Heart};
use model::{Area, Button, MenuStep, Target, Vec2};
use screen::{Floating, MenuItem, Mood, Want, WayOut};
use sender::WindowsOutlet;
use std::error::Error;
use std::ffi::OsString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use support::{Guessing, Log, Newest, Source};
use targets::{Finder, Look, OwnWindow, WindowsLook};
use words::Guesser;

/// How often to look at things that Windows does not tell about.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// What a crashed program ends with. Not 0 or 1, which mean "on purpose".
const CRASHED: i32 = 101;
/// Things that happen at once and are handled before the next picture.
const AT_ONCE: usize = 64;

/// What another thread could not get to work.
#[derive(Debug, Default)]
struct Failed {
    reader: AtomicBool,
    targets: AtomicBool,
}

/// Runs the app until the person quits it.
pub fn run(words: &[OsString]) -> Result<(), Box<dyn Error>> {
    let mut files = Files::in_usual_place(desktop::documents())?;
    support::write_crash_reports_to(files.crash_report(), env!("CARGO_PKG_VERSION"));
    let log = Log::open(&files.log()).ok();
    if let Some(log) = &log {
        log.add(&format!("started, version {}", env!("CARGO_PKG_VERSION")));
    }
    let (choices, wrong_settings) = files.new_settings().unwrap_or_default();
    let own_voice = OwnVoice::new();
    let mut settings = choices.usual;
    // Without the model Windows still does the typing.
    settings.brain.own_voice &= own_voice.is_there();
    let recording = recording_to_play(words)?;

    let mut icons = Floating::new()?;
    icons.icon(ICON, Mood::Off);
    let icon = icons.canvas().pixels().to_vec();
    let mut desktop = Desktop::open(&icon, NAME)?;
    let own = Arc::new(OwnWindow::default());
    let panel = OwnPanel::new(NAME, &icon, Arc::clone(&own))?;
    let off_keys = desktop.claim_off_keys();

    let failed = Arc::new(Failed::default());
    let finder = Finder::start({
        let (log, failed) = (log.clone(), Arc::clone(&failed));
        move || match WindowsLook::new(own) {
            Ok(eyes) => Some(Watched { eyes, log, looks: 0 }),
            Err(e) => {
                if let Some(log) = log {
                    log.add(&format!("this PC does not tell what is on the screen: {e}"));
                }
                failed.targets.store(true, Ordering::Relaxed);
                None
            }
        }
    })?;
    let guessing = Guessing::start(Guesser::english()?)?;
    let heart = Heart::start(std::io::stdout())?;
    let show = Arc::new(Newest::new());
    let learned = Arc::new(Newest::new());
    let (tell, told) = channel();
    let (errands, errand) = channel();
    let menu = Menu::knowing(files.menu_used());
    let reader = Reader::start({
        let tell = tell.clone();
        move |why: &str| {
            // Only when the app is ending.
            drop(tell.send(Told::Say(why.to_owned(), Mood::Warning)));
        }
    })?;

    let (habits, damaged) = files.habits();
    let around = Around { learned: so_far(&habits), ..Around::default() };
    let day = desktop::today();
    tell.send(Told::Day(day))?;
    tell.send(Told::Habits(Box::new(habits)))?;
    let has = |wanted: &str| words.iter().any(|word| word == wanted);
    let with_window = !has(QUIET) && !has(AGAIN);

    let input = std::thread::Builder::new().name("input".into()).spawn({
        let (show, waker, board) = (Arc::clone(&show), desktop.waker(), Arc::clone(finder.board()));
        let (learned, failed) = (Arc::clone(&learned), Arc::clone(&failed));
        move || {
            let ran = catch_unwind(AssertUnwindSafe(|| {
                let session = Session::new(WindowsOutlet::default(), settings, board, place_of);
                let source = Source::open(recording).unwrap_or_else(|e| {
                    if let Some(log) = &log {
                        log.add(&e.to_string());
                    }
                    failed.reader.store(true, Ordering::Relaxed);
                    Source::nothing()
                });
                let wake = || waker.wake();
                let around = input::Around {
                    told,
                    guessing,
                    heart,
                    show: &show,
                    learned: &learned,
                    errands,
                    wake: &wake,
                    log,
                };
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

    let mut app = App {
        files,
        choices,
        in_use: settings,
        tell,
        front: Front::default(),
        shelf: Shelf::new()?,
        icons,
        looked: Instant::now(),
        drawn: Instant::now(),
        menu,
        programs: Vec::new(),
        found: Arc::default(),
        panel,
        around,
        troubles: Troubles::default(),
        failed,
        day,
        missing: None,
        checker: Checker::start()?,
        speaking: Speaking::default(),
        own_voice,
        reader,
        listens: None,
        said_where: false,
        shows: with_window,
        fresh: false,
    };
    let running = desktop::running_programs();
    let running = || running.iter().map(String::as_str);
    let meddler = desktop::meddler(running());
    app.trouble(Trouble::Steam, desktop::is_steam_there(running()) && !app.choices.usual.steam_known);
    app.trouble(Trouble::Crashed, has(AGAIN));
    app.trouble(Trouble::OffKeys, !off_keys);
    for wrong in [wrong_settings, damaged, meddler.map(|(title, says)| Trouble::Meddler(title, says))]
        .into_iter()
        .flatten()
    {
        app.trouble(wrong, true);
    }
    app.around.auto_start = desktop::starts_with_windows();
    app.tell_about_speech();
    // Before the app's own window is in front.
    app.look_at_front();
    app.look_at_taste();
    app.know_programs();
    if with_window {
        app.open_panel();
    }
    app.tell_wrong_lines();
    let ended = app.run(&mut desktop, &show, &learned, &errand);
    // Hanging up ends the input thread, which lets go of everything.
    let (files, fresh) = (app.files.clone(), app.fresh);
    drop(app);
    if input.join().is_err() {
        // It never panics out of its thread.
    }
    // The last things it learned come with its end.
    if let Some(habits) = learned.take()
        && files.keep_habits(&habits).is_err()
    {
        // It is learned again next time.
    }
    if fresh && ended.is_ok() {
        // The guard starts the app again.
        std::process::exit(FRESH);
    }
    ended
}

/// `--play FILE` plays a recording instead of reading a controller.
fn recording_to_play(words: &[OsString]) -> Result<Option<Vec<recorder::Entry>>, Box<dyn Error>> {
    let Some(at) = words.iter().position(|word| word == "--play") else { return Ok(None) };
    let file = words.get(at + 1).ok_or("a recording has to come after --play")?;
    Ok(Some(recorder::read(&std::fs::read_to_string(file)?)?))
}

fn place_of(at: Vec2) -> Option<Place> {
    desktop::screen_at(at).map(|s| Place {
        all: s.all,
        free: s.free,
        zoom: s.zoom,
        next: desktop::screen_after(at).unwrap_or(s.all),
    })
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

struct App {
    files: Files,
    choices: Choices,
    /// What the session was told last.
    in_use: Settings,
    tell: Sender<Told>,
    front: Front,
    shelf: Shelf,
    /// Draws the icon near the clock.
    icons: Floating,
    looked: Instant,
    menu: Menu,
    /// The programs of the Start menu, and newer ones as they are found.
    programs: Vec<(String, PathBuf)>,
    found: Arc<Newest<Vec<(String, PathBuf)>>>,
    /// When the last picture was begun.
    drawn: Instant,
    panel: OwnPanel,
    around: Around,
    troubles: Troubles,
    failed: Arc<Failed>,
    day: u32,
    missing: Option<Missing>,
    checker: Checker,
    speaking: Speaking,
    own_voice: OwnVoice,
    reader: Reader,
    /// What the session thinks about listening. `None` when nobody speaks.
    listens: Option<bool>,
    /// The person knows where the app is when its window is closed.
    said_where: bool,
    /// The window is open or about to be, and tells about troubles itself.
    shows: bool,
    /// The app should end and start again.
    fresh: bool,
}

impl App {
    fn run(
        &mut self,
        desktop: &mut Desktop,
        show: &Newest<Show>,
        learned: &Newest<Habits>,
        errands: &Receiver<Wish>,
    ) -> Result<(), Box<dyn Error>> {
        loop {
            let moves = self.shelf.is_moving() || self.panel.is_moving();
            let waits = self.speaking.is_running() || self.own_voice.is_busy();
            let mut patience = match (moves, waits) {
                (true, _) => Duration::ZERO,
                (false, true) => ASK_EVERY,
                (false, false) => LOOK_EVERY,
            };
            for _ in 0..AT_ONCE {
                let next = desktop.next(std::mem::take(&mut patience));
                if next == Happening::Quiet {
                    break;
                }
                match self.answer(next, desktop, show) {
                    None => return Ok(()),
                    // Its thread ends the program itself after a crash.
                    Some(false) => return Err("the part that reads the controller has stopped".into()),
                    Some(true) => {}
                }
            }
            while let Ok(errand) = errands.try_recv() {
                match errand {
                    Wish::Open(which) => self.open_shortcut(which),
                    Wish::Command(heard) => self.command(&heard),
                    Wish::Read => self.reader.toggle(),
                    Wish::Menu(step) => self.menu_step(step),
                    Wish::Ask(_) | Wish::Feel(..) | Wish::Log(_) => {}
                }
            }
            if let Some(listens) = self.speaking.look() {
                if matches!(self.shelf.mode(), Mode::Writing { .. }) {
                    self.listens = Some(listens);
                    self.tell(Told::News(News::Listening(listens)));
                } else if listens {
                    // The bar is closed, but this has to be known.
                    self.tell(Told::Say(signs::STILL_LISTENS.into(), Mood::Warning));
                }
            }
            if self.own_voice.is_busy() {
                self.hear();
            }
            if self.looked.elapsed() >= LOOK_EVERY {
                self.look_around(learned);
            }
            // The controller tells more often than a screen can show.
            if moves || self.panel.is_open() {
                desktop::wait_for_picture(self.drawn);
            }
            self.drawn = Instant::now();
            let calm = self.around.calm || self.choices.usual.calm;
            let (here, own, windows, missing) =
                (self.in_use.brain.own_voice, &self.own_voice, &self.speaking, self.missing);
            let command = self.shelf.last().is_some_and(|now| now.commanding);
            let says = |button| if here { own.says(button, command) } else { windows.says(missing, button) };
            self.shelf.draw(calm, &says, &self.choices, self.menu.view());
            self.draw_panel(desktop);
            desktop.hear_mouse(self.choices.usual.learn_mouse);
            if self.fresh {
                return Ok(());
            }
        }
    }

    /// Handles one thing. `None` means that the app should end, and false
    /// that the input thread is gone.
    fn answer(&mut self, next: Happening, desktop: &mut Desktop, show: &Newest<Show>) -> Option<bool> {
        Some(match next {
            Happening::Woken => {
                if let Some(now) = show.take() {
                    self.follow_speaking(now.mode, now.commanding);
                    self.change_icon(&now, desktop);
                    self.shelf.put(now);
                }
                true
            }
            Happening::OtherWindow => self.look_at_front(),
            Happening::MouseUsed => self.tell(Told::Mouse(None)),
            Happening::MouseClicked(x, y) => self.tell(Told::Mouse(Some(Vec2::new(x as f32, y as f32)))),
            Happening::Away(away) => self.tell(Told::News(News::Locked(away))),
            Happening::ScreensChanged => self.tell(Told::ScreensChanged),
            Happening::OffKeys => self.tell(Told::News(News::OffOrOn)),
            Happening::IconClicked => return self.answer_icon(desktop),
            Happening::ShowPanel => self.open_panel(),
            Happening::Panel(used) => self.answer_panel(used),
            Happening::Quiet => true,
            Happening::Close => return None,
        })
    }

    /// Once a second: what Windows does not tell by itself.
    fn look_around(&mut self, learned: &Newest<Habits>) {
        self.looked = Instant::now();
        self.look_at_front();
        self.look_at_taste();
        self.read_settings();
        let day = desktop::today();
        if std::mem::replace(&mut self.day, day) != day {
            self.tell(Told::Day(day));
        }
        if self.panel.is_open() {
            self.checker.ask();
        }
        if let Some(missing) = self.checker.answer() {
            self.missing = missing;
            for all in
                [Missing::NewerWindows, Missing::Microphone, Missing::Permission, Missing::OnlineSpeech]
            {
                // Only Windows' own typing needs these.
                let needed = !self.in_use.brain.own_voice;
                self.trouble(trouble(all), needed && missing == Some(all));
            }
        }
        self.tell_about_speech();
        self.trouble(Trouble::NoReader, self.failed.reader.load(Ordering::Relaxed));
        self.trouble(Trouble::NoTargets, self.failed.targets.load(Ordering::Relaxed));
        if let Some(habits) = learned.take() {
            self.around.learned = so_far(&habits);
            self.keep_habits(&habits);
        }
    }

    fn look_at_taste(&mut self) {
        let desktop::Taste { dark, calm } = desktop::taste();
        (self.around.dark, self.around.calm) = (dark, calm);
    }

    /// Something is wrong, or no longer. While the window is closed, a sign
    /// tells about what can't wait.
    fn trouble(&mut self, what: Trouble, is: bool) {
        let news = self.troubles.set(what, is);
        if news && is && what.is_urgent() && !self.shows {
            self.tell(Told::Say(what.in_words(), Mood::Warning));
        }
    }

    fn keep_habits(&mut self, habits: &Habits) {
        let failed = self.files.keep_habits(habits).is_err();
        self.trouble(Trouble::LearnedNotSaved, failed);
    }

    fn change_icon(&mut self, now: &Show, desktop: &mut Desktop) {
        if self.shelf.last().is_some_and(|l| l.mode == now.mode && l.pad == now.pad) {
            return;
        }
        let mood = if matches!(now.mode, Mode::Off(_)) { Mood::Off } else { Mood::Moving };
        self.icons.icon(ICON, mood);
        desktop.tray.change(self.icons.canvas().pixels(), &format!("{NAME}: {}", now.pad));
    }

    /// Draws the window, and does what the person asks for in it.
    fn draw_panel(&mut self, desktop: &Desktop) {
        // What a click changes is in the next picture, and that is due now.
        for _ in 0..2 {
            if self.panel.is_open() {
                self.around.notices = self.troubles.notices();
                self.around.heard = self.panel.heard();
            }
            let facts = panel::facts(&self.choices, self.shelf.last(), &self.around);
            let wants = self.panel.refresh(&facts);
            if wants.is_empty() {
                break;
            }
            for want in wants {
                self.grant(want, desktop);
            }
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
                self.around.front.clone_from(&front.program);
            }
        }
        fine & self.use_choices()
    }

    fn read_settings(&mut self) {
        let Some((choices, wrong)) = self.files.new_settings() else { return };
        self.choices = choices;
        self.use_choices();
        for what in [Trouble::SettingsLine, Trouble::SettingsUnreadable] {
            self.trouble(what, wrong == Some(what));
        }
        if wrong.is_none() {
            self.tell(Told::Say("New settings are in use.".into(), Mood::Moving));
        }
        self.tell_wrong_lines();
    }

    fn tell_wrong_lines(&mut self) {
        let lines: Vec<String> = self.files.wrong_lines.iter().take(5).map(ToString::to_string).collect();
        if !lines.is_empty() {
            let text = format!("Settings file: check line {}.", lines.join(", "));
            self.tell(Told::Say(text, Mood::Warning));
        }
    }

    /// Follows the quick menu as the controller works it.
    fn menu_step(&mut self, step: MenuStep) {
        if step == MenuStep::Open {
            self.know_programs();
            let names: Vec<String> = self.programs.iter().map(|(name, _)| name.clone()).collect();
            self.menu.open(desktop::open_windows(), &names, &self.in_use.brain);
        }
        let Some(chosen) = self.menu.step(step) else { return };
        self.files.keep_menu_used(&self.menu.used);
        match chosen {
            MenuItem::Window(_, window) => desktop::go_to_window(window),
            // Only what was found in the Start menu is ever opened.
            MenuItem::Program(name) => {
                if let Some((_, path)) = self.programs.iter().find(|(known, _)| *known == name) {
                    desktop::open_file(path);
                }
            }
            MenuItem::Action(does) => {
                self.tell(Told::Run(does));
            }
        }
    }

    /// Takes the programs that were found last, and looks through the Start
    /// menu again on a thread of its own. New ones show the next time.
    fn know_programs(&mut self) {
        if let Some(programs) = self.found.take() {
            self.programs = programs;
        }
        let found = Arc::clone(&self.found);
        std::thread::spawn(move || found.put(desktop::start_menu_apps()));
    }

    /// Opens the address or the file of a shortcut. It is checked once more,
    /// because a file may have gone since the settings were read.
    fn open_shortcut(&mut self, which: u8) {
        let target = self.choices.opens.get(usize::from(which)).and_then(Option::as_deref);
        match target.map(|target| (may_open(target), target)) {
            Some((Open::Fine, target)) => desktop::open_file(std::path::Path::new(target)),
            _ => {
                let text = format!("Shortcut {}: the file is not there.", which + 1);
                self.tell(Told::Say(text, Mood::Warning));
            }
        }
    }

    /// Does what was meant by the words of a spoken command, when that is
    /// sure, and shows what was understood.
    fn command(&mut self, heard: &str) {
        let names: Vec<&str> = self.programs.iter().map(|(name, _)| name.as_str()).collect();
        let (says, mood) = match understand(heard, &names) {
            Meant::Action(does) => {
                self.tell(Told::Run(does));
                (format!("{}.", does.name()), Mood::Moving)
            }
            Meant::Program(i) => {
                let Some((name, path)) = self.programs.get(i) else { return };
                desktop::open_file(path);
                (format!("Opening {name}."), Mood::Moving)
            }
            Meant::Unsure => {
                (format!("Not sure, so nothing was done. Heard: \"{}\"", heard.trim()), Mood::Warning)
            }
        };
        self.tell(Told::Say(says, mood));
    }

    /// Tells the session what counts now, in this program.
    fn use_choices(&mut self) -> bool {
        let video = self.front.fills_screen && desktop::is_video(&self.front.program);
        let mut settings = self.choices.within(&self.front.program, video);
        settings.brain.own_voice &= self.own_voice.is_there();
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
        let failed = self.files.keep_settings(&self.choices).is_err();
        self.trouble(Trouble::SettingsNotSaved, failed);
        if !failed {
            // What was wrong in the file is overwritten.
            self.trouble(Trouble::SettingsLine, false);
            self.trouble(Trouble::SettingsUnreadable, false);
        }
    }

    fn open_panel(&mut self) -> bool {
        let place = self.shelf.last().map(|s| s.place).or_else(|| place_of(Vec2::ZERO));
        if let Some(place) = place {
            self.panel.open(place);
        }
        self.shows = self.panel.is_open();
        self.tell(Told::Window(self.panel.is_open()))
    }

    fn answer_panel(&mut self, used: Used) -> bool {
        if self.panel.take(used) {
            self.shows = false;
            if !std::mem::replace(&mut self.said_where, true) {
                let text = "Still running. Its icon is near the clock.";
                self.tell(Told::Say(text.into(), Mood::Moving));
            }
            return self.tell(Told::Window(false));
        }
        if used != Used::Placed {
            return true;
        }
        // Also when it was made small or came back.
        self.shows = self.panel.is_open();
        self.tell(Told::Window(self.shows))
    }

    fn grant(&mut self, want: Want, desktop: &Desktop) {
        match panel::apply(want, &mut self.choices, &mut self.around) {
            None => {}
            Some(Wanted::OnOff) => {
                self.tell(Told::News(News::OffOrOn));
            }
            Some(Wanted::Choices(keep)) => {
                self.use_choices();
                if keep {
                    self.keep_choices();
                }
            }
            Some(Wanted::AutoStart(on)) => self.change_auto_start(on),
            Some(Wanted::Forget) => {
                self.around.learned = screen::Learned::default();
                self.keep_habits(&Habits::default());
                self.tell(Told::Habits(Box::default()));
                self.menu.used = Counts::default();
                self.files.keep_menu_used(&self.menu.used);
            }
            Some(Wanted::Copy) => {
                let text = if desktop.copy_text(&self.choices.share_text()) {
                    "Your buttons are on the clipboard."
                } else {
                    "The clipboard is in use. Try again."
                };
                self.tell(Told::Say(text.into(), Mood::Moving));
            }
            Some(Wanted::Paste) => {
                let text = desktop.paste_text().unwrap_or_default();
                self.around.offer = Some(self.choices.with_shared(&text));
            }
            Some(Wanted::HoldStill) => {
                self.tell(Told::HoldStill);
            }
            Some(Wanted::WayOut(way)) => self.go_out(way),
            Some(Wanted::Download(true)) => {
                self.own_voice.download();
                self.tell_about_speech();
            }
            Some(Wanted::Download(false)) => {
                self.own_voice.stop_download();
                self.tell_about_speech();
            }
        }
    }

    /// Does something about a trouble.
    fn go_out(&mut self, way: WayOut) {
        match way {
            WayOut::Bluetooth => desktop::open_settings(SettingsPage::Bluetooth),
            WayOut::Speech => desktop::open_settings(SettingsPage::Speech),
            WayOut::Microphone => desktop::open_settings(SettingsPage::Microphone),
            WayOut::File => desktop::open_file(&self.files.settings()),
            WayOut::Folder => desktop::open_file(self.files.folder()),
            WayOut::UsualSettings => self.keep_choices(),
            WayOut::Again => self.fresh = true,
        }
    }

    fn change_auto_start(&mut self, on: bool) {
        let program = std::env::current_exe().ok().filter(|_| on);
        let refused = desktop::start_with_windows(program.as_deref(), QUIET).is_err();
        self.trouble(Trouble::AutoStart, refused);
        self.around.auto_start = desktop::starts_with_windows();
    }

    /// The words about speaking in the window.
    fn tell_about_speech(&mut self) {
        let names = self.shelf.last().map(|s| s.names);
        let button = speak_button(&self.choices).map(|b| button_name(names, b));
        self.around.voice_model = self.own_voice.model();
        let here = self.in_use.brain.own_voice;
        if let Some(about) = self.own_voice.about_model() {
            self.around.speech = (about, None);
            return;
        }
        if self.choices.usual.brain.own_voice && !here {
            let text = "The voice model is not on this PC yet. Until then Windows listens.";
            self.around.speech = (text.to_owned(), None);
            return;
        }
        self.around.speech = match (self.missing.filter(|_| !here), button) {
            (Some(missing), _) => {
                let what = trouble(missing);
                (what.in_words(), what.notice().way_out.map(|(_, way)| way))
            }
            (None, Some(button)) => (format!("Ready. Click into some text, press {button} and talk."), None),
            (None, None) => ("No button does this now. Choose one on the first page.".to_owned(), None),
        };
    }

    /// Watches whether Windows listens, from when the person asks for it.
    fn follow_speaking(&mut self, mode: Mode, commanding: bool) {
        let wants = if let Mode::Writing { listening } = mode { Some(listening) } else { None };
        let here = self.in_use.brain.own_voice;
        if wants == Some(true) && self.listens != wants && here {
            self.give_hint(commanding);
        }
        self.own_voice.follow(wants.filter(|_| here), self.front.window);
        if wants == self.listens {
            return;
        }
        self.listens = wants;
        if wants == Some(true) && !here {
            self.checker.ask();
        }
        self.speaking.want(wants == Some(true) && !here, desktop::who_listens());
    }

    /// Tells the voice typing which words to expect.
    fn give_hint(&mut self, commanding: bool) {
        if !commanding {
            self.own_voice.words(&self.choices.words);
            return;
        }
        self.know_programs();
        let names: Vec<&str> = self.programs.iter().map(|(name, _)| name.as_str()).collect();
        self.own_voice.words(&command_hint(&names));
    }

    /// Takes what the app's own voice typing has to tell.
    fn hear(&mut self) {
        // Words must not land in a window that has just come to the front.
        self.look_at_front();
        let (tell, arrived) = self.own_voice.look(self.front.window);
        for told in tell {
            self.tell(told);
        }
        if arrived {
            self.choices.usual.brain.own_voice = true;
            self.use_choices();
            self.keep_choices();
            self.tell(Told::Say(
                "Speak to type now works on this PC, without the internet.".into(),
                Mood::Moving,
            ));
        }
        self.tell_about_speech();
    }

    /// `None` means that the person wants to quit.
    fn answer_icon(&mut self, desktop: &Desktop) -> Option<bool> {
        let is_on = !matches!(self.shelf.mode(), Mode::Off(OffReason::Person | OffReason::Game));
        let pick = |text: &str, ticked| Entry::Pick { text: text.to_owned(), ticked };
        let entries = [
            Entry::Note(self.shelf.last().map_or_else(|| "No controller".into(), |s| s.pad.clone())),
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
/// what was learned. Zero for no name, as for the app's own window, where
/// people practise and do not work.
fn number_for(program: &str) -> u64 {
    if program.is_empty() {
        return 0;
    }
    program
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325, |all, byte| (all ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3))
}
