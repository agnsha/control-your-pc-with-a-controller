//! Pages and windows as their programs describe them.

use super::*;

/// A picture of a window: every line, whether it can be used, and its words.
fn read(text: &str) -> Vec<(Thing, bool, &str)> {
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    lines
        .map(|line| {
            let (what, words) = line.split_once('|').unwrap();
            let yes = what.starts_with('!');
            let parts: Vec<&str> = what.trim_start_matches('!').split_whitespace().collect();
            let control = match parts[0] {
                "button" => Control::Button,
                "checkbox" => Control::CheckBox,
                "combo" => Control::Combo,
                "edit" => Control::Edit,
                "link" => Control::Link,
                "listitem" => Control::ListItem,
                "radio" => Control::Radio,
                "scrollbar" => Control::ScrollBar,
                "slider" => Control::Slider,
                "tab" => Control::Tab,
                "text" => Control::Text,
                "image" => Control::Image,
                "around" => Control::Around,
                other => panic!("{other}"),
            };
            let can = parts[1].split('+').fold(Can::default(), |all, word| {
                all.and(match word {
                    "invoke" => Can::INVOKE,
                    "toggle" => Can::TOGGLE,
                    "select" => Can::SELECT,
                    "expand" => Can::EXPAND,
                    "scroll" => Can::SCROLL,
                    "focus" => Can::FOCUS,
                    "read_only" => Can::READ_ONLY,
                    "-" => Can::default(),
                    other => panic!("{other}"),
                })
            });
            let at: Vec<f32> = parts[2..].iter().map(|n| n.parse().unwrap()).collect();
            (Thing { area: Area::new(at[0], at[1], at[2], at[3]), control, can, name: 0 }, yes, words.trim())
        })
        .collect()
}

/// What version 0.3.0 took: every enabled thing of some kinds, and everything
/// that can be pressed.
fn as_before(thing: &Thing) -> bool {
    !matches!(thing.control, Control::Text | Control::Image | Control::Around | Control::ScrollBar)
        || thing.can.any(Can::INVOKE)
        || thing.can.any(Can::SCROLL)
}

#[test]
fn only_what_can_be_used_is_a_target() {
    let pages = [
        ("chat answer", include_str!("chat-answer.txt")),
        ("shop", include_str!("shop.txt")),
        ("folder and settings", include_str!("explorer.txt")),
    ];
    let (mut old_wrong, mut all) = (0, 0);
    for (name, page) in pages {
        let page = read(page);
        let things: Vec<Thing> = page.iter().map(|(thing, ..)| *thing).collect();
        let window = things[0].area;
        let found = usable(&things, window, 0);
        for (thing, yes, words) in &page {
            // Two lines can have the same place, such as a link and its words.
            let same = page.iter().any(|(t, yes, _)| *yes && t.area == thing.area);
            let is = found.iter().any(|f| f.area == thing.area);
            assert_eq!(is, *yes || same, "{name}: {words}");
            old_wrong += u32::from(as_before(thing) && !yes && !same);
            all += u32::from(!yes);
        }
        let targets = page.iter().filter(|(_, yes, _)| *yes).count();
        assert_eq!(found.len(), targets, "{name}: nothing twice");
    }
    println!("things that can't be used but were targets: {old_wrong} of {all} before, 0 now");
    assert!(old_wrong > 15);
}

#[test]
fn the_numbers_of_a_list_are_no_targets() {
    // What somebody saw: a frame around the 1, 2, 3 and 4 of an answer.
    let page = read(include_str!("chat-answer.txt"));
    let things: Vec<Thing> = page.iter().map(|(thing, ..)| *thing).collect();
    let numbered = Area::new(410.0, 134.0, 1130.0, 278.0);
    let there = usable(&things, things[0].area, 0);
    assert!(!there.iter().any(|f| f.kind != TargetKind::Scroll && holds(numbered, f.area)));
}

#[test]
fn text_boxes_and_lists_keep_their_kind() {
    let page = read(include_str!("chat-answer.txt"));
    let things: Vec<Thing> = page.iter().map(|(thing, ..)| *thing).collect();
    let found = usable(&things, things[0].area, 3);
    let count = |kind| found.iter().filter(|f| f.kind == kind && f.window == 3).count();
    assert_eq!((count(TargetKind::Text), count(TargetKind::Scroll)), (1, 2));
}
