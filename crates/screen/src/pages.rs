//! The pages of the window, apart from the one for practice.

use crate::canvas::Align;
use crate::facts::{Facts, Look, Slide, Switch, Want, WayOut};
use crate::motion::id;
use crate::pad;
use crate::theme as t;
use crate::ui::{Kind, Ui};
use crate::window::{LEFT, RIGHT, Sheet, Window, does_icon};
use brain::Does;
use model::{Area, Button, Vec2};

const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn title(ui: &mut Ui, says: &str, under: &str) {
    let theme = ui.t;
    ui.c.text(says, at(LEFT, 50.0), t::TITLE, Align::Left, theme.text);
    ui.c.text(under, at(LEFT, 74.0), t::BODY, Align::Left, theme.soft);
}

// The controller and its buttons.

pub(crate) fn home(w: &mut Window, facts: &Facts) {
    let ui = &mut w.ui;
    let theme = ui.t;
    let there = facts.pad.name.is_some();
    let (says, under) = match (there, facts.on) {
        (true, true) => ("Ready when you are", "Your controller moves the pointer."),
        (true, false) => {
            ("Taking a break", facts.why_off.unwrap_or("Switched off. The controller does nothing."))
        }
        (false, _) => ("Connect your controller", "With a cable, or over Bluetooth."),
    };
    ui.enters("home", 0, |ui| {
        title(ui, says, under);
        if !there {
            // There is nothing to switch, but something to do.
            let place = Area::new(RIGHT - 206.0, 30.0, RIGHT, 68.0);
            if ui.button(id("home bluetooth", 0), place, Some("bluetooth"), "Bluetooth settings", Kind::Main)
            {
                w.wants.push(Want::WayOut(WayOut::Bluetooth));
            }
            return;
        }
        let switch = Area::new(RIGHT - 150.0, 24.0, RIGHT, 70.0);
        let words = if facts.on { "On" } else { "Off" };
        ui.c.text(words, at(RIGHT - 56.0, 51.0), t::NAME, Align::Right, theme.soft);
        if ui.switch(id("home on", 0), switch, at(RIGHT - 44.0, 33.0), facts.on) {
            w.wants.push(Want::OnOff);
        }
    });
    let ui = &mut w.ui;
    ui.enters("home", 1, |ui| {
        let card = Area::new(LEFT, 94.0, RIGHT, 372.0);
        ui.card(card);
        let middle = at(card.middle().x, card.min.y + 142.0);
        ui.clipped(card, |ui| pad::draw(ui, middle, 0.98, &facts.pad, None));
        fixed_rows(ui, facts, card);
    });
    let ui = &mut w.ui;
    let mut open = None;
    ui.enters("home", 2, |ui| {
        for want in programs(ui, facts, 390.0, &mut open) {
            w.wants.push(want);
        }
    });
    // The home button has its place below the others.
    let grid = facts.layout.iter().copied().filter(|(button, _)| *button != Button::Home);
    for (i, (button, does)) in grid.enumerate() {
        let (column, row) = (i % 3, i / 3);
        let wide = (RIGHT - LEFT - 24.0) / 3.0;
        let min = at(LEFT + column as f32 * (wide + 12.0), 444.0 + row as f32 * 64.0);
        let area = Area { min, max: min + at(wide, 60.0) };
        let ui = &mut w.ui;
        ui.enters("home", 3 + row, |ui| {
            if button_row(ui, facts, button, does, area, i) {
                open = Some(Sheet::Button(button));
            }
        });
    }
    let ui = &mut w.ui;
    ui.enters("home", 6, |ui| {
        let (share, options) = (facts.names.of(Button::Share), facts.names.of(Button::Options));
        let says = format!("Hold {share} and {options} for a second to switch the controller off or on.");
        ui.c.text(&says, at(RIGHT, 660.0), t::SMALL, Align::Right, theme.faint);
        if let Some((_, does)) = facts.layout.iter().find(|(button, _)| *button == Button::Home) {
            let says = format!("{} button: {}", facts.names.of(Button::Home), does.name());
            let place = Area::new(LEFT, 640.0, LEFT + 290.0, 670.0);
            if ui.button(id("home button", 0), place, Some(does_icon(*does)), &says, Kind::Plain) {
                open = Some(Sheet::Button(Button::Home));
            }
        }
    });
    if let Some(sheet) = open {
        w.open_sheet(sheet);
    }
}

/// What always does the same, beside the picture.
fn fixed_rows(ui: &mut Ui, facts: &Facts, card: Area) {
    let theme = ui.t;
    let (names, pad) = (facts.names, &facts.pad);
    let pushed = |stick: Vec2| stick.length() > 0.15;
    let arrows = [Button::Up, Button::Down, Button::DpadLeft, Button::DpadRight];
    let wheel = if facts.switches.contains(&Switch::Wheel) { "Quick wheel" } else { "Nothing yet" };
    let hop = if facts.switches.contains(&Switch::Hop) { "Next button" } else { "Arrow keys" };
    let left = [
        (names.left_trigger(), "Aim by tilting", pad.triggers[0] > 0.1),
        (names.of(Button::L1), wheel, pad.buttons.has(Button::L1)),
        ("Arrows", hop, arrows.into_iter().any(|b| pad.buttons.has(b))),
        ("Left stick", "Scroll", pushed(pad.sticks[0])),
    ];
    let right = [
        (names.right_trigger(), "Click", pad.triggers[1] > 0.1),
        ("Touchpad", "Mouse", pad.touches.iter().any(Option::is_some) || pad.buttons.has(Button::Touchpad)),
        ("Right stick", "Pointer", pushed(pad.sticks[1])),
        ("", "Flick to jump", false),
    ];
    for (rows, x, align) in [(left, card.min.x + 22.0, Align::Left), (right, card.max.x - 22.0, Align::Right)]
    {
        for (i, (name, does, lit)) in rows.into_iter().enumerate() {
            let y = card.min.y + 52.0 + i as f32 * 56.0;
            let lit = ui.m.fade(id(name, 41 + i), lit);
            let ink = theme.soft.mix(theme.accent, lit);
            if name.is_empty() {
                ui.c.text(does, at(x, y - 12.0), t::SMALL, align, theme.faint);
                continue;
            }
            ui.c.text(name, at(x, y), t::SMALL, align, ink);
            ui.c.text(does, at(x, y + 18.0), t::NAME, align, theme.text.mix(theme.accent, lit));
        }
    }
}

/// For which programs the buttons on this page count.
fn programs(ui: &mut Ui, facts: &Facts, top: f32, open: &mut Option<Sheet>) -> Vec<Want> {
    let theme = ui.t;
    let mut wants = Vec::new();
    let mut x = LEFT;
    let all = [(None, "Everywhere")];
    let some = facts.programs.iter().enumerate().map(|(i, name)| (Some(i), name.as_str()));
    for (i, (which, name)) in all.into_iter().chain(some).enumerate() {
        let chosen = facts.program == which;
        let wide = ui.c.width(name, t::LABEL) + 28.0;
        if x + wide > RIGHT - 180.0 {
            break;
        }
        let area = Area::new(x, top, x + wide, top + 34.0);
        let touch = ui.touch(id("program", i), area);
        let on = ui.m.fade(id("program on", i), chosen);
        ui.giving(touch, area, |ui| {
            ui.c.fill(area, 17.0, theme.raised.fade(touch.over * (1.0 - on)));
            ui.c.fill(area, 17.0, theme.tint.fade(on));
            let ink = theme.soft.mix(theme.text, on.max(touch.over));
            ui.c.text(name, area.middle() + at(0.0, 4.5), t::LABEL, Align::Center, ink);
        });
        if touch.clicked {
            wants.push(Want::Program(which));
        }
        x += wide + 6.0;
    }
    let area = Area::new(RIGHT - 172.0, top, RIGHT, top + 34.0);
    if ui.button(id("ready made", 0), area, Some("wand-sparkles"), "Ready-made & more", Kind::Plain) {
        *open = Some(Sheet::ReadyMade);
    }
    wants
}

fn button_row(ui: &mut Ui, facts: &Facts, button: Button, does: Does, area: Area, i: usize) -> bool {
    let theme = ui.t;
    let touch = ui.touch(id("button", i), area);
    let lit = ui.m.fade(id("button lit", i), facts.pad.buttons.has(button));
    ui.giving(touch, area, |ui| {
        ui.card(area);
        ui.c.fill(area, 16.0, theme.text.fade(touch.over * 0.04));
        ui.c.edge(area, 16.0, 1.5, theme.accent.fade(lit));
        let y = area.middle().y;
        ui.c.icon(does_icon(does), at(area.min.x + 27.0, y), 18.0, theme.soft.mix(theme.accent, lit));
        // Not every make has a name of its own for pressing a stick.
        let name = match facts.names.of(button) {
            "Left stick" => "Press left stick",
            "Right stick" => "Press right stick",
            name => name,
        };
        let room = area.size().x - 80.0;
        let second = facts.holds.iter().find(|(b, d)| *b == button && *d != Does::Nothing);
        // A second job gets a third line, and the others move up for it.
        let up = if second.is_some() { 7.0 } else { 0.0 };
        ui.c.short(does.name(), at(area.min.x + 50.0, y - 2.0 - up), t::NAME, room, Align::Left, theme.text);
        ui.c.text(name, at(area.min.x + 50.0, y + 15.0 - up), t::SMALL, Align::Left, theme.soft);
        if let Some((_, held)) = second {
            let says = format!("Hold: {}", held.name());
            ui.c.short(&says, at(area.min.x + 50.0, y + 23.0), t::SMALL, room, Align::Left, theme.accent);
        }
        ui.c.icon("chevron-right", at(area.max.x - 20.0, y), 15.0, theme.faint.fade(0.5 + touch.over * 0.5));
    });
    touch.clicked
}

// How the pointer moves.

pub(crate) fn aim(w: &mut Window, facts: &Facts) {
    let on = |s: Switch| facts.switches.contains(&s);
    let mut wants = Vec::new();
    w.ui.enters("aim", 0, |ui| title(ui, "Aim", "Push a little to steer. Flick to jump."));
    let tries = &mut w.tries;
    w.ui.enters("aim", 1, |ui| {
        let card = Area::new(LEFT, 94.0, RIGHT, 252.0);
        ui.card(card);
        try_here(ui, card, tries);
    });
    let mut y = 262.0;
    for (i, (switch, icon, name, says)) in [
        (
            Switch::LockOn,
            "zap",
            "Jump with a flick",
            "Flick the right stick and let go: lightly for near, all the way for far.",
        ),
        (
            Switch::Frame,
            "square",
            "Show where it lands",
            "A thin, faint line around the button, for a moment.",
        ),
        (
            Switch::NextMove,
            "circle-dot",
            "Show the next move",
            "A fainter line around what you probably want next. Press the right stick to go there.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let area = Area::new(LEFT, y, RIGHT, y + 48.0);
        w.ui.enters("aim", 2 + i, |ui| {
            ui.card(area);
            if switch_row(ui, id("aim", i), area, icon, name, says, on(switch)) {
                wants.push(Want::Switch(switch, !on(switch)));
            }
        });
        y += 54.0;
    }
    y += 4.0;
    w.ui.enters("aim", 5, |ui| {
        let area = Area::new(LEFT, y, RIGHT, y + 246.0);
        ui.card(area);
        let rows = [
            (Slide::Pointer, "Pointer speed", "How fast steering is"),
            (Slide::Reach, "Jump distance", "How far a flick reaches"),
            (Slide::Magnet, "Magnet", "Takes the last few pixels when you stop beside a button"),
            (Slide::Scroll, "Scroll speed", "How fast pages move"),
        ];
        for (i, (slide, name, says)) in rows.into_iter().enumerate() {
            let top = area.min.y + 5.0 + i as f32 * 59.0;
            slide_row(ui, facts, slide, name, says, top, i, &mut wants);
        }
    });
    w.wants.append(&mut wants);
}

/// A few things to try the pointer on.
fn try_here(ui: &mut Ui, card: Area, tries: &mut u32) {
    let theme = ui.t;
    let spots = [
        (96.0, 52.0, 92.0),
        (268.0, 106.0, 120.0),
        (404.0, 46.0, 72.0),
        (560.0, 104.0, 104.0),
        (674.0, 50.0, 84.0),
    ];
    let names = ["Inbox", "New folder", "Save", "Downloads", "Send"];
    for (i, ((x, y, wide), name)) in spots.into_iter().zip(names).enumerate() {
        let middle = card.min + at(x, y);
        let area = Area { min: middle - at(wide / 2.0, 18.0), max: middle + at(wide / 2.0, 18.0) };
        let touch = ui.touch(id("try", i), area);
        if touch.clicked {
            *tries = tries.wrapping_add(1);
        }
        ui.giving(touch, area, |ui| {
            ui.c.fill(
                area,
                10.0,
                theme.raised.mix(theme.raised_over, touch.over).mix(theme.accent, touch.down),
            );
            let ink = theme.text.mix(theme.on_accent, touch.down);
            ui.c.text(name, area.middle() + at(0.0, 4.5), t::LABEL, Align::Center, ink);
        });
    }
    let says = match *tries {
        0 => "Try it here. Nothing in this box does anything.".to_owned(),
        1 => "One hit.".to_owned(),
        n => format!("{n} hits."),
    };
    ui.c.text(&says, at(card.min.x + 20.0, card.max.y - 16.0), t::SMALL, Align::Left, theme.faint);
}

pub(crate) fn switch_row(
    ui: &mut Ui,
    id: u64,
    area: Area,
    icon: &str,
    name: &str,
    says: &str,
    on: bool,
) -> bool {
    let theme = ui.t;
    let y = area.middle().y;
    let lit = ui.m.fade(id ^ 0x55, on);
    ui.c.icon(icon, at(area.min.x + 30.0, y), 19.0, theme.soft.mix(theme.accent, lit));
    ui.c.text(name, at(area.min.x + 58.0, y - 3.0), t::NAME, Align::Left, theme.text);
    ui.c.short(
        says,
        at(area.min.x + 58.0, y + 16.0),
        t::SMALL,
        area.size().x - 140.0,
        Align::Left,
        theme.soft,
    );
    ui.switch(id, area, at(area.max.x - 62.0, y - 13.0), on)
}

#[allow(clippy::too_many_arguments)]
fn slide_row(
    ui: &mut Ui,
    facts: &Facts,
    slide: Slide,
    name: &str,
    says: &str,
    top: f32,
    i: usize,
    wants: &mut Vec<Want>,
) {
    let theme = ui.t;
    if i > 0 {
        ui.c.fill(Area::new(LEFT + 20.0, top, RIGHT - 20.0, top + 1.0), 0.0, theme.line);
    }
    let Some((_, share, value)) = facts.slides.iter().find(|(s, ..)| *s == slide) else { return };
    ui.c.text(name, at(LEFT + 22.0, top + 26.0), t::NAME, Align::Left, theme.text);
    ui.c.text(says, at(LEFT + 22.0, top + 45.0), t::SMALL, Align::Left, theme.soft);
    let area = Area::new(RIGHT - 322.0, top + 14.0, RIGHT - 76.0, top + 46.0);
    if let Some((share, done)) = ui.slider(id("slide", i), area, *share) {
        wants.push(Want::Slide(slide, share, done));
    }
    ui.c.text(value, at(RIGHT - 22.0, top + 35.0), t::LABEL, Align::Right, theme.soft);
}

// What can be switched on.

struct Extra {
    switch: Switch,
    icon: &'static str,
    name: &'static str,
    says: &'static str,
}

const EXTRAS: [Extra; 13] = [
    Extra {
        switch: Switch::Wheel,
        icon: "circle-dot",
        name: "Quick wheel",
        says: "Hold {L1}, point with the right stick, let go. You choose the slices.",
    },
    Extra {
        switch: Switch::Hop,
        icon: "move-diagonal-2",
        name: "Hop with the arrows",
        says: "The arrows go from button to button. In a text they stay arrows.",
    },
    Extra {
        switch: Switch::LearnMouse,
        icon: "mouse",
        name: "Learn from the mouse",
        says: "Real clicks teach what you click. Only numbers are kept.",
    },
    Extra {
        switch: Switch::GlideScroll,
        icon: "wind",
        name: "Gliding pages",
        says: "Let go of the stick and the page glides on, as on a phone.",
    },
    Extra {
        switch: Switch::Video,
        icon: "clapperboard",
        name: "Buttons for video",
        says: "Play, skip and full screen while a video fills the screen.",
    },
    Extra {
        switch: Switch::Gestures,
        icon: "hand",
        name: "Touchpad gestures",
        says: "Two fingers zoom, and swipe back and forward.",
    },
    Extra {
        switch: Switch::Carry,
        icon: "move",
        name: "Carry a window",
        says: "A slice on the wheel. One stick moves the window, one sizes it.",
    },
    Extra {
        switch: Switch::Swipes,
        icon: "chevrons-up",
        name: "Very fast flicks",
        says: "Straight up shows all windows, straight down the taskbar.",
    },
    Extra {
        switch: Switch::FindPointer,
        icon: "radar",
        name: "Find the pointer",
        says: "Shake the right stick and a ring closes in on it.",
    },
    Extra {
        switch: Switch::Laser,
        icon: "presentation",
        name: "Laser dot",
        says: "A slice on the wheel. A red dot on the pointer, for talks.",
    },
    Extra {
        switch: Switch::SleepLight,
        icon: "moon",
        name: "Sleeping light",
        says: "The light goes out when you put the controller down.",
    },
    Extra {
        switch: Switch::Rumble,
        icon: "vibrate",
        name: "Ticks",
        says: "A small tick when the pointer lands.",
    },
    Extra {
        switch: Switch::Light,
        icon: "sun",
        name: "Light shows the mode",
        says: "Blue for pointing, green for speaking, red for off.",
    },
];

pub(crate) fn extras(w: &mut Window, facts: &Facts) {
    w.ui.enters("extras", 0, |ui| {
        title(ui, "Extras", "All optional. Switch on what sounds good.");
    });
    let l1 = facts.names.of(Button::L1);
    let mut edit = false;
    for (i, extra) in EXTRAS.iter().enumerate() {
        // Three in a row, and the last four in two rows of two, so that none
        // is left alone.
        let (column, row, columns) =
            if i < 9 { (i % 3, i / 3, 3.0) } else { ((i - 9) % 2, 3 + (i - 9) / 2, 2.0) };
        let wide = (RIGHT - LEFT + 12.0) / columns - 12.0;
        let min = at(LEFT + column as f32 * (wide + 12.0), 94.0 + row as f32 * 120.0);
        let area = Area { min, max: min + at(wide, 112.0) };
        let on = facts.switches.contains(&extra.switch);
        let mut clicked = false;
        w.ui.enters("extras", 1 + row, |ui| {
            let theme = ui.t;
            let touch = ui.touch(id("extra", i), area);
            clicked = touch.clicked;
            let lit = ui.m.fade(id("extra on", i), on);
            ui.card(area);
            ui.c.fill(area, 16.0, theme.text.fade(touch.over * 0.03));
            let badge = Area { min: min + at(14.0, 12.0), max: min + at(44.0, 42.0) };
            ui.c.fill(badge, 9.0, theme.raised.mix(theme.accent, lit));
            ui.c.icon(extra.icon, badge.middle(), 18.0, theme.soft.mix(theme.on_accent, lit));
            ui.switch_only(id("extra", i), touch, at(area.max.x - 60.0, min.y + 14.0), on);
            ui.c.text(extra.name, min + at(14.0, 62.0), t::STRONG, Align::Left, theme.text);
            let says = extra.says.replace("{L1}", l1);
            ui.c.paragraph(&says, min + at(14.0, 81.0), t::SMALL, wide - 26.0, Align::Left, theme.soft);
            if extra.switch == Switch::Wheel && on {
                let place = Area::new(area.max.x - 132.0, min.y + 11.0, area.max.x - 68.0, min.y + 43.0);
                edit |= ui.button(id("wheel edit", 0), place, None, "Edit", Kind::Plain);
            }
        });
        if clicked {
            w.wants.push(Want::Switch(extra.switch, !on));
        }
    }
    if edit {
        w.open_sheet(Sheet::Wheel(None));
    }
}

// Everything else.

pub(crate) fn settings(w: &mut Window, facts: &Facts) {
    let on = |s: Switch| facts.switches.contains(&s);
    let mut wants = Vec::new();
    let (mut guide, mut forget, mut speaking) = (false, false, false);
    w.ui.enters("settings", 0, |ui| title(ui, "Settings", facts.version));
    w.ui.enters("settings", 1, |ui| {
        let theme = ui.t;
        let area = Area::new(LEFT, 94.0, RIGHT, 158.0);
        ui.card(area);
        ui.c.icon("contrast", at(LEFT + 30.0, 126.0), 19.0, theme.soft);
        ui.c.text("Look", at(LEFT + 58.0, 131.0), t::NAME, Align::Left, theme.text);
        let looks = [Look::Auto, Look::Light, Look::Dark];
        let chosen = looks.iter().position(|l| *l == facts.look).unwrap_or(0);
        let place = Area::new(RIGHT - 348.0, 108.0, RIGHT - 18.0, 144.0);
        if let Some(i) = ui.choices(id("look", 0), place, &["Like Windows", "Light", "Dark"], chosen) {
            wants.extend(looks.get(i).map(|look| Want::Look(*look)));
        }
    });
    let rows = [
        (
            Switch::Calm,
            "wind",
            "Less movement",
            "Things fade and no longer slide. Windows' own setting counts too.",
        ),
        (Switch::Games, "gamepad-2", "Leave games alone", "Switches itself off while a game is in front."),
        (Switch::AutoStart, "rocket", "Start with Windows", "Without opening this window."),
    ];
    w.ui.enters("settings", 2, |ui| {
        let area = Area::new(LEFT, 170.0, RIGHT, 350.0);
        ui.card(area);
        for (i, (switch, icon, name, says)) in rows.into_iter().enumerate() {
            let top = 170.0 + i as f32 * 60.0;
            if i > 0 {
                ui.c.fill(Area::new(LEFT + 20.0, top, RIGHT - 20.0, top + 1.0), 0.0, ui.t.line);
            }
            let row = Area::new(LEFT, top, RIGHT, top + 60.0);
            if switch_row(ui, id("settings", i), row, icon, name, says, on(switch)) {
                wants.push(Want::Switch(switch, !on(switch)));
            }
        }
    });
    w.ui.enters("settings", 3, |ui| {
        let area = Area::new(LEFT, 362.0, RIGHT, 662.0);
        ui.card(area);
        type Row<'a> = (&'a str, &'a str, &'a str, Option<&'a str>);
        let rows: [Row<'_>; 5] = [
            ("mic", "Speak to type", &facts.speech, Some("Change")),
            (
                "rotate-ccw",
                "Pointer moves by itself",
                "Put the controller on a table and let the app measure it.",
                Some("Measure"),
            ),
            (
                "graduation-cap",
                "Show me around",
                "The guide from the first start, on your own controller.",
                Some("Start"),
            ),
            (
                "brain",
                "What it learned about you",
                "Only numbers, and only on this PC.",
                (facts.learned.known > 0.0).then_some("Forget"),
            ),
            ("folder-open", "Settings file", "Everything here as plain text, and more.", Some("Open")),
        ];
        for (i, (icon, name, says, action)) in rows.into_iter().enumerate() {
            let top = 362.0 + i as f32 * 60.0;
            let theme = ui.t;
            if i > 0 {
                ui.c.fill(Area::new(LEFT + 20.0, top, RIGHT - 20.0, top + 1.0), 0.0, theme.line);
            }
            ui.c.icon(icon, at(LEFT + 30.0, top + 30.0), 19.0, theme.soft);
            ui.c.text(name, at(LEFT + 58.0, top + 27.0), t::NAME, Align::Left, theme.text);
            ui.c.short(says, at(LEFT + 58.0, top + 46.0), t::SMALL, 540.0, Align::Left, theme.soft);
            let Some(says) = action else { continue };
            let wide = ui.button_wide(false, says);
            let place = Area::new(RIGHT - 18.0 - wide, top + 13.0, RIGHT - 18.0, top + 47.0);
            if ui.button(id("settings do", i), place, None, says, Kind::Plain) {
                match i {
                    0 => speaking = true,
                    1 => wants.push(Want::HoldStill),
                    2 => guide = true,
                    3 => forget = true,
                    _ => wants.push(Want::File),
                }
            }
        }
    });
    w.wants.append(&mut wants);
    if guide {
        w.show_guide();
        w.ui.m.keep_going();
    }
    if forget {
        w.open_sheet(Sheet::Forget);
    }
    if speaking {
        w.open_sheet(Sheet::Speak);
    }
}
