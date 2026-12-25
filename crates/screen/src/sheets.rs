//! What opens in front of a page.

use crate::canvas::Align;
use crate::facts::{Facts, ReadyMade, Switch, VoiceModel, Want};
use crate::motion::id;
use crate::pages::switch_row;
use crate::theme as t;
use crate::ui::{Kind, Ui};
use crate::window::{Sheet, Window, does_icon};
use brain::{Does, GROUPS};
use model::{Area, Vec2};

const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

pub(crate) const fn size(sheet: Sheet, speak_here: bool) -> Vec2 {
    match sheet {
        Sheet::Button(_) => at(640.0, 342.0),
        Sheet::Wheel(_) => at(720.0, 600.0),
        Sheet::ReadyMade => at(600.0, 474.0),
        Sheet::Shortcuts => at(600.0, 484.0),
        Sheet::Paste | Sheet::Forget => at(420.0, 214.0),
        Sheet::Speak if speak_here => at(480.0, 440.0),
        Sheet::Speak => at(480.0, 312.0),
    }
}

/// Draws it, and answers whether it is done.
pub(crate) fn draw(w: &mut Window, sheet: Sheet, area: Area, facts: &Facts) -> bool {
    match sheet {
        Sheet::Button(button) => {
            let held = w.held;
            let jobs = if held { &facts.holds } else { &facts.layout };
            let now = jobs.iter().find(|(b, _)| *b == button).map(|(_, does)| *does);
            let whose = facts.program.and_then(|i| facts.programs.get(i));
            let under = whose.map_or_else(|| "In every program".to_owned(), |name| format!("Only in {name}"));
            let closed = head(&mut w.ui, area, facts.names.of(button), &under);
            let tabs = Area::new(area.max.x - 290.0, area.min.y + 20.0, area.max.x - 68.0, area.min.y + 56.0);
            if let Some(i) = w.ui.choices(id("press or hold", 0), tabs, &["Press", "Hold"], usize::from(held))
            {
                (w.held, w.group) = (i == 1, None);
                w.ui.m.keep_going();
            }
            let picked =
                list(&mut w.ui, Area { min: area.min + at(20.0, 84.0), max: area.max }, now, &mut w.group);
            let want = if held { Want::Hold } else { Want::Button };
            w.wants.extend(picked.map(|does| want(button, does)));
            closed || picked.is_some()
        }
        Sheet::Wheel(slice) => wheel(w, slice, area, facts),
        Sheet::ReadyMade => ready_made(w, area, facts),
        Sheet::Shortcuts => shortcuts(w, area, facts),
        Sheet::Paste => paste(w, area, facts),
        Sheet::Forget => forget(w, area),
        Sheet::Speak => speak(w, area, facts),
    }
}

fn head(ui: &mut Ui, area: Area, title: &str, under: &str) -> bool {
    let theme = ui.t;
    ui.c.text(title, area.min + at(28.0, 42.0), t::HEAD, Align::Left, theme.text);
    ui.c.text(under, area.min + at(28.0, 63.0), t::SMALL, Align::Left, theme.soft);
    let close = Area::new(area.max.x - 52.0, area.min.y + 22.0, area.max.x - 20.0, area.min.y + 54.0);
    ui.button(id("sheet close", 0), close, Some("x"), "", Kind::Quiet)
}

/// Everything that a button can do, one group at a time. It opens with the
/// group of what the button does now.
fn list(ui: &mut Ui, area: Area, now: Option<Does>, group: &mut Option<usize>) -> Option<Does> {
    let theme = ui.t;
    let of_now = GROUPS.iter().position(|(_, all)| now.is_some_and(|d| all.contains(&d)));
    let chosen = group.or(of_now).unwrap_or(0);
    let names = GROUPS.map(|(name, _)| name);
    let tabs = Area { min: area.min + at(4.0, 0.0), max: at(area.max.x - 24.0, area.min.y + 34.0) };
    if let Some(i) = ui.choices(id("group", 0), tabs, &names, chosen) {
        *group = Some(i);
        ui.m.keep_going();
    }
    let area = Area { min: area.min + at(0.0, 46.0), ..area };
    let columns = 3;
    let wide = (area.size().x - 20.0) / columns as f32;
    let mut picked = None;
    for (i, does) in GROUPS.get(chosen).map_or(&[][..], |g| g.1).iter().copied().enumerate() {
        let min = area.min + at((i % columns) as f32 * wide, (i / columns) as f32 * 41.0);
        let place = Area { min, max: min + at(wide - 6.0, 37.0) };
        let touch = ui.touch(id("does", i), place);
        let on = now == Some(does);
        ui.giving(touch, place, |ui| {
            ui.c.fill(place, 10.0, if on { theme.tint } else { theme.text.fade(touch.over * 0.07) });
            let ink = if on { theme.accent } else { theme.soft };
            ui.c.icon(does_icon(does), min + at(20.0, 18.5), 16.0, ink);
            let ink = if on { theme.accent } else { theme.text };
            ui.c.short(
                does.name(),
                min + at(40.0, 23.5),
                t::Type { size: 14.0, ..t::NAME },
                wide - 50.0,
                Align::Left,
                ink,
            );
        });
        if touch.clicked {
            picked = Some(does);
        }
    }
    picked
}

/// The place of a slice of the wheel around its middle, counted clockwise from
/// the top.
pub(crate) fn slice_place(slice: usize, far: f32) -> Vec2 {
    let turn = slice as f32 / 8.0 * std::f32::consts::TAU;
    at(turn.sin() * far, -turn.cos() * far)
}

fn wheel(w: &mut Window, slice: Option<usize>, area: Area, facts: &Facts) -> bool {
    let theme = w.ui.t;
    let Some(slice) = slice else {
        let mut open = None;
        let ui = &mut w.ui;
        let l1 = facts.names.of(model::Button::L1);
        let closed = head(
            ui,
            area,
            "Quick wheel",
            &format!("Hold {l1} and point with the right stick. Click a slice to change it."),
        );
        let middle = at(area.middle().x, area.min.y + 312.0);
        ui.c.ring(middle, 66.0, 1.5, theme.line);
        ui.c.icon("joystick", middle, 26.0, theme.faint);
        for (i, does) in facts.wheel.into_iter().enumerate() {
            let by = slice_place(i, 172.0);
            // Wider than high, because words are.
            let place = middle + at(by.x * 1.24, by.y);
            let box_ = Area { min: place - at(64.0, 39.0), max: place + at(64.0, 39.0) };
            let touch = ui.touch(id("slice", i), box_);
            ui.giving(touch, box_, |ui| {
                ui.c.fill(box_, 16.0, theme.raised.mix(theme.raised_over, touch.over));
                ui.c.icon(does_icon(does), place - at(0.0, 10.0), 22.0, theme.accent);
                ui.c.short(does.name(), place + at(0.0, 22.0), t::SMALL, 120.0, Align::Center, theme.text);
            });
            if touch.clicked {
                open = Some(i);
            }
        }
        let place = Area::new(area.min.x + 24.0, area.max.y - 54.0, area.min.x + 184.0, area.max.y - 20.0);
        if ui.button(id("usual wheel", 0), place, Some("rotate-ccw"), "Usual slices", Kind::Quiet) {
            w.wants.push(Want::UsualWheel);
        }
        if open.is_some() {
            w.group = None;
            w.sheet = Some((Sheet::Wheel(open), false));
            w.ui.m.keep_going();
        }
        return closed;
    };
    let sides =
        ["Up", "Up and right", "Right", "Down and right", "Down", "Down and left", "Left", "Up and left"];
    let closed = head(&mut w.ui, area, sides.get(slice).copied().unwrap_or("Slice"), "On the quick wheel");
    let now = facts.wheel.get(slice).copied();
    let picked = list(&mut w.ui, Area { min: area.min + at(20.0, 84.0), max: area.max }, now, &mut w.group);
    if let Some(does) = picked {
        w.wants.push(Want::Wheel(slice, does));
    }
    if picked.is_some() {
        // Back to the wheel, to see it there.
        w.sheet = Some((Sheet::Wheel(None), false));
        w.ui.m.keep_going();
    }
    closed
}

fn ready_made(w: &mut Window, area: Area, facts: &Facts) -> bool {
    let whose = facts.program.and_then(|i| facts.programs.get(i));
    let under = whose.map_or_else(|| "For every program".to_owned(), |name| format!("Only for {name}"));
    let closed = head(&mut w.ui, area, "Ready-made buttons", &under);
    let kinds = [
        (ReadyMade::Browser, "globe", "Browser", "Back, next tab, close tab and refresh"),
        (ReadyMade::Reading, "book-open", "Reading", "Page down, page up and full screen"),
        (ReadyMade::Slides, "presentation", "Slides", "Next, previous, a laser dot and the end"),
        (ReadyMade::Video, "clapperboard", "Video", "Play, full screen and the next one"),
        (ReadyMade::Usual, "rotate-ccw", "As usual", "Every button does what it did at first"),
    ];
    let mut picked = None;
    for (i, (kind, icon, name, says)) in kinds.into_iter().enumerate() {
        let ui = &mut w.ui;
        let theme = ui.t;
        let top = area.min.y + 84.0 + i as f32 * 63.0;
        let place = Area::new(area.min.x + 20.0, top, area.max.x - 20.0, top + 57.0);
        let touch = ui.touch(id("kind", i), place);
        ui.giving(touch, place, |ui| {
            ui.c.fill(place, 14.0, theme.raised.fade(0.7).mix(theme.raised_over, touch.over));
            let y = place.middle().y;
            ui.c.icon(icon, at(place.min.x + 30.0, y), 20.0, theme.accent);
            ui.c.text(name, at(place.min.x + 58.0, y - 2.0), t::NAME, Align::Left, theme.text);
            ui.c.text(says, at(place.min.x + 58.0, y + 16.0), t::SMALL, Align::Left, theme.soft);
        });
        if touch.clicked {
            picked = Some(kind);
        }
    }
    let place = Area::new(area.min.x + 20.0, area.max.y - 56.0, area.min.x + 204.0, area.max.y - 20.0);
    if w.ui.button(id("to shortcuts", 0), place, Some("command"), "Your shortcuts", Kind::Plain) {
        w.sheet = Some((Sheet::Shortcuts, false));
        w.ui.m.keep_going();
    }
    let y = area.max.y - 56.0;
    let copy = Area::new(area.min.x + 212.0, y, area.min.x + 396.0, y + 36.0);
    let copied = w.ui.button(id("copy buttons", 0), copy, Some("copy"), "Copy my buttons", Kind::Plain);
    if copied {
        w.wants.push(Want::CopyButtons);
    }
    let paste = Area::new(area.min.x + 404.0, y, area.max.x - 20.0, y + 36.0);
    if w.ui.button(id("paste buttons", 0), paste, Some("clipboard-paste"), "Paste buttons", Kind::Plain) {
        w.wants.push(Want::PasteButtons);
        w.sheet = Some((Sheet::Paste, false));
        w.ui.m.keep_going();
    }
    w.wants.extend(picked.map(Want::ReadyMade));
    closed || picked.is_some() || copied
}

/// Asks before buttons from somebody else are used.
fn paste(w: &mut Window, area: Area, facts: &Facts) -> bool {
    let ui = &mut w.ui;
    let theme = ui.t;
    ui.c.text("Buttons from the clipboard", area.min + at(28.0, 46.0), t::HEAD, Align::Left, theme.text);
    let (says, differs) =
        facts.offer.as_ref().map_or(("Reading the clipboard.", false), |(s, d)| (s.as_str(), *d));
    ui.c.paragraph(says, area.min + at(28.0, 76.0), t::BODY, area.size().x - 56.0, Align::Left, theme.soft);
    let y = area.max.y - 58.0;
    let keep = Area::new(area.max.x - 262.0, y, area.max.x - 142.0, y + 36.0);
    let take = Area::new(area.max.x - 134.0, y, area.max.x - 24.0, y + 36.0);
    let kept =
        ui.button(id("paste", 0), keep, None, if differs { "Keep mine" } else { "Close" }, Kind::Plain);
    let used = differs && ui.button(id("paste", 1), take, None, "Use them", Kind::Main);
    if used {
        w.wants.push(Want::UseButtons);
    }
    kept || used
}

fn shortcuts(w: &mut Window, area: Area, facts: &Facts) -> bool {
    let ui = &mut w.ui;
    let theme = ui.t;
    let closed = head(ui, area, "Your shortcuts", "Give them to a button or a slice of the wheel.");
    for (i, says) in facts.shortcuts.iter().enumerate().take(8) {
        let y = area.min.y + 108.0 + i as f32 * 40.0;
        let name = format!("Shortcut {}", i + 1);
        ui.c.text(&name, at(area.min.x + 28.0, y), t::NAME, Align::Left, theme.text);
        let (says, ink) =
            if says == "nothing" { ("not set yet", theme.faint) } else { (says.as_str(), theme.soft) };
        ui.c.short(says, at(area.min.x + 150.0, y), t::BODY, area.size().x - 180.0, Align::Left, ink);
    }
    let y = area.max.y - 56.0;
    let place = Area::new(area.min.x + 20.0, y, area.min.x + 220.0, y + 36.0);
    if ui.button(id("shortcut file", 0), place, Some("file-text"), "Open settings file", Kind::Main) {
        w.wants.push(Want::File);
    }
    ui.c.text(
        "Change them there, and save.",
        at(area.min.x + 236.0, y + 23.0),
        t::SMALL,
        Align::Left,
        theme.soft,
    );
    closed
}

fn speak(w: &mut Window, area: Area, facts: &Facts) -> bool {
    let closed = head(&mut w.ui, area, "Speak to type", "Who writes down what you say.");
    let ui = &mut w.ui;
    let theme = ui.t;
    let wide = area.size().x - 56.0;
    let place = Area { min: area.min + at(28.0, 82.0), max: area.min + at(area.size().x - 28.0, 118.0) };
    let chosen = usize::from(!facts.speak_here);
    if let Some(picked) = ui.choices(id("speak with", 0), place, &["This PC", "Windows"], chosen) {
        w.wants.push(Want::SpeakHere(picked == 0));
    }
    let about = "This PC needs no internet and no account, after one download from \
        huggingface.co. Windows sends your voice to Microsoft.";
    ui.c.paragraph(about, area.min + at(28.0, 144.0), t::SMALL, wide, Align::Left, theme.soft);
    let ink = if facts.speech_needs.is_some() { theme.amber } else { theme.text };
    ui.c.paragraph(&facts.speech, area.min + at(28.0, 208.0), t::BODY, wide, Align::Left, ink);
    let drops = facts.switches.contains(&Switch::NoFillers);
    let line = Area::new(area.min.x + 28.0, area.min.y + 260.0, area.max.x - 28.0, area.min.y + 308.0);
    if facts.speak_here
        && switch_row(
            ui,
            id("fillers", 0),
            line,
            "audio-lines",
            "Leave out um and uh",
            "Writes only the words.",
            drops,
        )
    {
        w.wants.push(Want::Switch(Switch::NoFillers, !drops));
    }
    if facts.speak_here {
        let names = "Names it gets wrong? Add them after \"your words\" in the settings file.";
        ui.c.paragraph(names, area.min + at(28.0, 330.0), t::SMALL, wide, Align::Left, theme.soft);
    }
    let y = area.max.y - 56.0;
    let place = Area::new(area.min.x + 28.0, y, area.min.x + 228.0, y + 36.0);
    match (facts.voice_model, facts.speech_needs) {
        (VoiceModel::Arriving(_), _) => {
            if ui.button(id("speak get", 0), place, Some("x"), "Stop the download", Kind::Plain) {
                w.wants.push(Want::StopDownload);
            }
        }
        (_, Some(way)) => {
            if ui.button(id("speak get", 0), place, Some("mic"), "Open its settings", Kind::Plain) {
                w.wants.push(Want::WayOut(way));
            }
        }
        (VoiceModel::Missing, None) => {
            if ui.button(id("speak get", 0), place, None, "Download (190 MB)", Kind::Main) {
                w.wants.push(Want::Download);
            }
        }
        (VoiceModel::There, None) => {}
    }
    closed
}

fn forget(w: &mut Window, area: Area) -> bool {
    let ui = &mut w.ui;
    let theme = ui.t;
    ui.c.text("Forget what it learned?", area.min + at(28.0, 46.0), t::HEAD, Align::Left, theme.text);
    let says = "The app starts over and learns your aim again. This can't be undone.";
    ui.c.paragraph(says, area.min + at(28.0, 76.0), t::BODY, area.size().x - 56.0, Align::Left, theme.soft);
    let y = area.max.y - 58.0;
    let keep = Area::new(area.max.x - 262.0, y, area.max.x - 142.0, y + 36.0);
    let forget = Area::new(area.max.x - 134.0, y, area.max.x - 24.0, y + 36.0);
    let kept = ui.button(id("forget", 0), keep, None, "Keep it", Kind::Plain);
    let gone = ui.button(id("forget", 1), forget, None, "Forget", Kind::Danger);
    if gone {
        w.wants.push(Want::Forget);
    }
    kept || gone
}
