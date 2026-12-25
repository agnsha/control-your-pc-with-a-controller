//! The app's own window. It gets facts, draws itself, and answers with what
//! the person wants.

use crate::canvas::{Align, Canvas, Moved};
use crate::facts::{Facts, Look, Notice, Want};
use crate::motion::id;
use crate::practice::Game;
use crate::theme::{self as t, DARK, LIGHT};
use crate::ui::{Input, Kind, Ui};
use crate::{guide, pages, sheets};
use brain::Does;
use model::{Area, Button, TargetKind, Vec2};

/// Width and height that it is laid out for.
pub const WINDOW: (f32, f32) = (1040.0, 716.0);

pub(crate) const SIDE: f32 = 212.0;
/// Where the pages are.
pub(crate) const LEFT: f32 = SIDE + 32.0;
pub(crate) const RIGHT: f32 = WINDOW.0 - 32.0;

/// The pages, in the order of the list at the side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The picture of the controller, and what its buttons do.
    #[default]
    Home,
    /// How the pointer moves.
    Aim,
    /// A game, and how well the app knows the person.
    Practice,
    /// What can be switched on.
    Extras,
    /// Everything else.
    Settings,
}

impl Page {
    /// All of them.
    pub const ALL: [Self; 5] = [Self::Home, Self::Aim, Self::Practice, Self::Extras, Self::Settings];

    const fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::Home => ("Controller", "gamepad-2"),
            Self::Aim => ("Aim", "target"),
            Self::Practice => ("Practice", "trophy"),
            Self::Extras => ("Extras", "sparkles"),
            Self::Settings => ("Settings", "settings-2"),
        }
    }
}

/// What is open in front of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// What one button does.
    Button(Button),
    /// The quick wheel, and the slice that is being changed.
    Wheel(Option<usize>),
    /// Buttons that fit a kind of program.
    ReadyMade,
    /// The person's own shortcuts.
    Shortcuts,
    /// Use the buttons from the clipboard?
    Paste,
    /// Really forget what was learned?
    Forget,
    /// Who types what is said.
    Speak,
}

/// The state of the window, and how it is drawn.
#[derive(Debug)]
pub struct Window {
    pub(crate) ui: Ui,
    pub(crate) page: Page,
    /// The sheet, and whether it is on its way out.
    pub(crate) sheet: Option<(Sheet, bool)>,
    pub(crate) guide: Option<guide::Guide>,
    pub(crate) game: Game,
    /// Dots that were clicked on the page for aiming.
    pub(crate) tries: u32,
    /// The sheet of a button shows what it does when held.
    pub(crate) held: bool,
    /// The group of actions that is shown, once one was chosen.
    pub(crate) group: Option<usize>,
    put_away: Vec<&'static str>,
    text_box: Option<Area>,
    pub(crate) wants: Vec<Want>,
}

const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

impl Window {
    /// Prepares fonts and icons.
    ///
    /// # Errors
    /// If a font inside the app is damaged.
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self {
            ui: Ui::new()?,
            page: Page::default(),
            sheet: None,
            guide: None,
            game: Game::default(),
            tries: 0,
            held: false,
            group: None,
            put_away: Vec::new(),
            text_box: None,
            wants: Vec::new(),
        })
    }

    /// The picture that was drawn last.
    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.ui.c
    }

    /// Takes in what the mouse and the keyboard do.
    pub fn take(&mut self, input: Input) {
        self.ui.take(input);
    }

    /// Something is still moving, so another picture is wanted soon.
    #[must_use]
    pub const fn is_moving(&self) -> bool {
        self.ui.m.is_busy()
    }

    /// Everything in it that can be used, in pixels, for the controller to
    /// jump to.
    #[must_use]
    pub fn places(&self) -> Vec<(Area, TargetKind)> {
        self.ui.places()
    }

    /// Where the guide wants a real box for text, in pixels, for the person to
    /// speak into.
    #[must_use]
    pub const fn text_box(&self) -> Option<Area> {
        self.text_box
    }

    /// Goes to a page, as when it is chosen from elsewhere.
    pub fn go_to(&mut self, page: Page) {
        (self.page, self.sheet) = (page, None);
    }

    /// Opens a sheet, for tests and pictures.
    pub fn open_sheet(&mut self, sheet: Sheet) {
        (self.held, self.group) = (false, None);
        self.sheet = Some((sheet, false));
    }

    /// Starts the guide from its first step.
    pub fn show_guide(&mut self) {
        self.guide = Some(guide::Guide::default());
    }

    /// The guide is on show.
    #[must_use]
    pub const fn guides(&self) -> bool {
        self.guide.is_some()
    }

    /// The window was closed. It opens again where it was, without what was
    /// in front.
    pub fn closed(&mut self) {
        self.sheet = None;
        self.game = Game::default();
        self.ui.take(Input::Away);
    }

    /// Is it drawn in dark colours?
    #[must_use]
    pub const fn is_dark(facts: &Facts) -> bool {
        match facts.look {
            Look::Auto => facts.dark,
            Look::Light => false,
            Look::Dark => true,
        }
    }

    /// The colours around the picture: of the title bar, and of the real text
    /// box, first its letters and then what is behind them.
    #[must_use]
    pub const fn colours(facts: &Facts) -> [[u8; 3]; 3] {
        let theme = if Self::is_dark(facts) { DARK } else { LIGHT };
        [theme.side.rgb(), theme.text.rgb(), theme.card.rgb()]
    }

    /// Draws everything, and tells what the person wants. `now_s` is any
    /// clock in seconds.
    pub fn frame(&mut self, now_s: f64, width: u32, height: u32, facts: &Facts) -> Vec<Want> {
        let (width, height) = (width.max(1), height.max(1));
        let theme = if Self::is_dark(facts) { DARK } else { LIGHT };
        let scale = (width as f32 / WINDOW.0).min(height as f32 / WINDOW.1);
        let calm = facts.calm || facts.switches.contains(&crate::Switch::Calm);
        self.ui.begin(now_s, theme, calm, scale, (width, height));
        // A window of another shape has the page in its middle.
        let by = at((width as f32 / scale - WINDOW.0) / 2.0, (height as f32 / scale - WINDOW.1) / 2.0);
        let before = self.ui.c.placed();
        self.ui.c.fill(Area::new(-4.0, -4.0, by.x + SIDE, height as f32 / scale + 4.0), 0.0, theme.side);
        self.ui.c.go(Moved { by: at(by.x.max(0.0), by.y.max(0.0)), ..Moved::default() });
        if facts.first_time && self.guide.is_none() {
            self.show_guide();
        }
        self.text_box = None;
        if self.guide.is_some() {
            self.draw_guide(facts);
        } else {
            self.draw_side(facts);
            self.draw_page(facts);
            self.draw_notice(facts);
            self.draw_sheet(facts);
        }
        self.ui.c.back_to(before);
        self.ui.finish();
        std::mem::take(&mut self.wants)
    }

    fn draw_side(&mut self, facts: &Facts) {
        let ui = &mut self.ui;
        let theme = ui.t;
        let place = Page::ALL.iter().position(|p| *p == self.page).unwrap_or(0);
        let y = ui.m.glide(id("side", 99), 78.0 + place as f32 * 44.0);
        ui.c.glide(Area::new(12.0, y, SIDE - 12.0, y + 38.0), 10.0, theme.tint);
        ui.c.icon_drawn("gamepad-2", at(32.0, 37.0), 24.0, 2.0, theme.accent);
        ui.c.text("Controller app", at(52.0, 42.5), t::STRONG, Align::Left, theme.text);
        for (i, page) in Page::ALL.into_iter().enumerate() {
            let top = 78.0 + i as f32 * 44.0;
            let area = Area::new(12.0, top, SIDE - 12.0, top + 38.0);
            let touch = ui.touch(id("side", i), area);
            let chosen = ui.m.fade(id("side on", i), page == self.page);
            ui.c.fill(area, 10.0, theme.text.fade(touch.over * (1.0 - chosen) * 0.05));
            let (name, icon) = page.name();
            let ink = theme.soft.mix(theme.text, touch.over.max(chosen));
            ui.c.icon(icon, at(32.0, top + 19.0), 18.0, ink.mix(theme.accent, chosen));
            ui.c.text(
                name,
                at(52.0, top + 24.0),
                if page == self.page { t::STRONG } else { t::NAME },
                Align::Left,
                ink,
            );
            if touch.clicked && page != self.page {
                self.page = page;
                ui.m.keep_going();
            }
        }
        // The controller, at the foot.
        let y = WINDOW.1 - 62.0;
        ui.c.fill(Area::new(16.0, y - 14.0, SIDE - 16.0, y - 13.0), 0.0, theme.line);
        let there = facts.pad.name.is_some();
        let (dot, says) = match (there, facts.on) {
            (true, true) => (theme.good, "In charge"),
            (true, false) => (theme.amber, facts.why_off.unwrap_or("Switched off")),
            (false, _) => (theme.faint, "No controller"),
        };
        ui.c.dot(at(26.0, y + 8.0), 4.5, dot);
        let name = facts.pad.name.as_deref().unwrap_or(says);
        ui.c.short(name, at(40.0, y + 13.0), t::LABEL, SIDE - 56.0, Align::Left, theme.text);
        if there {
            ui.c.text(says, at(40.0, y + 32.0), t::SMALL, Align::Left, theme.soft);
            if let Some((percent, charging)) = facts.pad.battery {
                let low = percent <= 20 && !charging;
                let icon = if charging {
                    "battery-charging"
                } else if low {
                    "battery-low"
                } else {
                    "battery"
                };
                let ink = if low { theme.amber } else { theme.soft };
                let words = format!("{percent} %");
                let wide = ui.c.text(&words, at(SIDE - 18.0, y + 32.0), t::SMALL, Align::Right, ink);
                ui.c.icon(icon, at(SIDE - 28.0 - wide, y + 28.0), 15.0, ink);
            }
        }
    }

    fn draw_page(&mut self, facts: &Facts) {
        match self.page {
            Page::Home => pages::home(self, facts),
            Page::Aim => pages::aim(self, facts),
            Page::Practice => crate::practice::page(self, facts),
            Page::Extras => pages::extras(self, facts),
            Page::Settings => pages::settings(self, facts),
        }
    }

    /// The first thing that is wrong and was not put away, at the foot.
    fn draw_notice(&mut self, facts: &Facts) {
        self.put_away.retain(|code| facts.notices.iter().any(|n| n.code == *code));
        let Some(notice) = facts.notices.iter().find(|n| !self.put_away.contains(&n.code)).copied() else {
            return;
        };
        let ui = &mut self.ui;
        let theme = ui.t;
        let whose = id(notice.code, 7);
        let there = ui.m.appear(whose, true, 0.15);
        let by = if ui.m.calm { 0.0 } else { (1.0 - there) * 24.0 };
        let area = Area::new(LEFT, WINDOW.1 - 72.0, RIGHT, WINDOW.1 - 12.0);
        let mut out = None;
        ui.moved(Moved { by: at(0.0, by), fade: there, ..Moved::default() }, |ui| {
            ui.c.shadow(area, 16.0, 26.0, 8.0, theme.shadow.fade(0.9));
            ui.c.fill(area, 16.0, theme.card.mix(theme.amber, 0.10));
            ui.c.edge(area, 16.0, 1.0, theme.amber.fade(0.4));
            let y = area.middle().y;
            ui.c.icon("triangle-alert", at(area.min.x + 30.0, y), 20.0, theme.amber);
            let right = notice_buttons(ui, &notice, area, &mut out);
            ui.c.text(notice.title, at(area.min.x + 54.0, y - 5.0), t::STRONG, Align::Left, theme.text);
            let room = right - area.min.x - 66.0;
            ui.c.short(notice.says, at(area.min.x + 54.0, y + 16.0), t::SMALL, room, Align::Left, theme.soft);
        });
        match out {
            Some(Some(way)) => self.wants.push(Want::WayOut(way)),
            Some(None) => {
                self.put_away.push(notice.code);
                self.wants.push(Want::PutAway(notice.code));
            }
            None => {}
        }
    }

    fn draw_sheet(&mut self, facts: &Facts) {
        let Some((sheet, leaves)) = self.sheet else { return };
        let there = self.ui.m.appear(id("sheet", 0), !leaves, 0.0);
        if leaves && there < 0.02 {
            self.sheet = None;
            return;
        }
        self.ui.cover();
        let theme = self.ui.t;
        let whole = Area::new(-400.0, -400.0, WINDOW.0 + 400.0, WINDOW.1 + 400.0);
        let away = self.ui.touch(id("sheet", 1), whole).clicked;
        self.ui.c.fill(whole, 0.0, theme.dim.fade(there));
        let size = sheets::size(sheet, facts.speak_here);
        let middle = at(SIDE / 2.0 + WINDOW.0 / 2.0, WINDOW.1 / 2.0);
        let area = Area { min: middle - size * 0.5, max: middle + size * 0.5 };
        let zoom = if self.ui.m.calm { 1.0 } else { 0.96 + 0.04 * there };
        let how = Moved { zoom, about: middle, fade: there, ..Moved::default() };
        let before = self.ui.c.placed();
        self.ui.c.go(how);
        // Clicks on the sheet itself close nothing.
        self.ui.touch(id("sheet", 2), area);
        self.ui.c.shadow(area, 22.0, 60.0, 24.0, theme.shadow);
        self.ui.c.fill(area, 22.0, if theme.dark { theme.card } else { theme.back.mix(theme.card, 0.6) });
        self.ui.c.edge(area, 22.0, 1.0, if theme.dark { theme.shine } else { theme.line });
        let done = sheets::draw(self, sheet, area, facts);
        self.ui.c.back_to(before);
        if (away || done || self.ui.escape) && !leaves && self.sheet.is_some_and(|(now, _)| now == sheet) {
            self.sheet = Some((sheet, true));
            self.ui.m.keep_going();
        }
    }

    fn draw_guide(&mut self, facts: &Facts) {
        let Some(mut guide) = self.guide.take() else { return };
        let is_over = guide.draw(&mut self.ui, &mut self.wants, facts);
        self.text_box = guide.text_box().filter(|_| !is_over).map(|area| {
            let scale = self.ui.c.placed_scale();
            let min = self.ui.c.to_pixels(area.min);
            Area { min, max: min + area.size() * scale }
        });
        if is_over {
            self.wants.push(Want::GuideSeen);
            self.page = Page::Home;
            self.ui.m.keep_going();
        } else {
            self.guide = Some(guide);
        }
    }
}

/// The buttons at the right end of a notice. Returns where they begin.
fn notice_buttons(ui: &mut Ui, notice: &Notice, area: Area, out: &mut Option<Option<crate::WayOut>>) -> f32 {
    let y = area.middle().y;
    let close = Area::new(area.max.x - 46.0, y - 16.0, area.max.x - 14.0, y + 16.0);
    if ui.button(id(notice.code, 1), close, Some("x"), "", Kind::Quiet) {
        *out = Some(None);
    }
    let mut right = close.min.x - 8.0;
    if let Some((says, way)) = notice.way_out {
        let wide = ui.button_wide(false, says);
        let place = Area::new(right - wide, y - 17.0, right, y + 17.0);
        if ui.button(id(notice.code, 2), place, None, says, Kind::Plain) {
            *out = Some(Some(way));
        }
        right -= wide + 8.0;
    }
    right
}

/// The picture for what a button does.
pub(crate) const fn does_icon(does: Does) -> &'static str {
    match does {
        Does::Click => "mouse-pointer-click",
        Does::RightClick => "clipboard-list",
        Does::MiddleClick => "mouse",
        Does::Speak | Does::SayCommand => "mic",
        Does::ReadAloud => "volume-2",
        Does::Enter => "corner-down-left",
        Does::Escape => "circle-x",
        Does::Erase => "delete",
        Does::Tab => "arrow-right",
        Does::Copy => "copy",
        Does::Paste => "clipboard-paste",
        Does::Undo => "undo-2",
        Does::Middle => "circle-dot",
        Does::StartMenu => "layout-grid",
        Does::Windows => "square-stack",
        Does::Taskbar => "panels-top-left",
        Does::Desktop => "monitor",
        Does::Screenshot => "camera",
        Does::NextTab => "app-window",
        Does::CloseTab => "x",
        Does::Refresh => "refresh-cw",
        Does::FullScreen => "maximize",
        Does::VideoFullScreen => "tv",
        Does::Back => "arrow-left",
        Does::Forward => "redo-2",
        Does::PlayPause => "play",
        Does::NextTrack => "skip-forward",
        Does::PreviousTrack => "skip-back",
        Does::NextSlide => "chevron-right",
        Does::PreviousSlide => "chevron-left",
        Does::Laser => "presentation",
        Does::Carry => "move",
        Does::Mute => "volume-x",
        Does::Keyboard => "keyboard",
        Does::NewTab => "plus",
        Does::ReopenTab => "rotate-ccw",
        Does::PreviousTab => "app-window-mac",
        Does::SelectAll => "scan-search",
        Does::Cut => "scissors",
        Does::Redo => "redo-2",
        Does::Save => "file-text",
        Does::ClipboardHistory => "layers",
        Does::Emoji => "smile",
        Does::SnapLeft => "arrow-left",
        Does::SnapRight => "arrow-right",
        Does::Maximize => "maximize",
        Does::Minimize => "minimize",
        Does::NextScreen => "monitor-up",
        Does::VolumeUp => "volume-2",
        Does::VolumeDown => "volume-1",
        Does::ZoomIn => "search",
        Does::ZoomOut => "minus",
        Does::Shortcut1
        | Does::Shortcut2
        | Does::Shortcut3
        | Does::Shortcut4
        | Does::Shortcut5
        | Does::Shortcut6
        | Does::Shortcut7
        | Does::Shortcut8 => "command",
        Does::QuickMenu => "grip",
        Does::SlowPointer => "circle-dot",
        Does::DragLock => "mouse-pointer-click",
        Does::MagnifyIn => "search",
        Does::MagnifyOut => "minimize",
        Does::MagnifyOff => "scan-search",
        Does::Search => "search",
        Does::Settings => "settings-2",
        Does::Explorer => "folder-open",
        Does::NewDesktop => "plus",
        Does::PreviousDesktop => "arrow-left",
        Does::NextDesktop => "arrow-right",
        Does::CloseWindow => "x",
        Does::Nothing => "minus",
    }
}

#[cfg(test)]
mod tests;
