//! What somebody meant by a spoken command. Plain words in, an answer out.
//!
//! It answers only when it is sure. The words are compared as a whole, so a
//! sentence that merely has "close tab" in it does nothing.

use crate::layout::Does;

/// What was meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meant {
    /// One of the app's actions.
    Action(Does),
    /// The program of this number in the list that was given.
    Program(usize),
    /// Nothing is done.
    Unsure,
}

/// How alike words must be, from 0 to 1, to count as heard.
const ALIKE: f32 = 0.8;
/// The best answer must be this much better than the next one.
const CLEAR: f32 = 0.08;

/// Other words for the actions, besides their names. Actions that are not in
/// here and in [`NEVER`] are reached by their names alone.
const OTHER_WORDS: &[(Does, &[&str])] = &[
    (Does::Click, &["left click"]),
    (Does::Escape, &["escape", "cancel"]),
    (Does::Enter, &["press enter"]),
    (Does::Tab, &["press tab", "tab key"]),
    (Does::Copy, &["copy that", "copy this"]),
    (Does::Paste, &["paste that", "paste it"]),
    (Does::Undo, &["undo that"]),
    (Does::Save, &["save it", "save this", "save file"]),
    (Does::StartMenu, &["open start menu", "windows menu"]),
    (Does::Windows, &["show windows", "switch window", "task view", "all windows"]),
    (Does::Taskbar, &["task bar", "open taskbar"]),
    (Does::Desktop, &["show desktop", "desktop", "go to desktop", "minimize all"]),
    (Does::Screenshot, &["take screenshot", "screen shot", "take a picture of screen"]),
    (Does::NewTab, &["open new tab"]),
    (Does::CloseTab, &["close this tab"]),
    (Does::ReopenTab, &["reopen tab", "bring back tab", "undo close tab"]),
    (Does::PreviousTab, &["last tab"]),
    (Does::Refresh, &["reload", "refresh page", "reload page"]),
    (Does::Back, &["go back"]),
    (Does::Forward, &["go forward"]),
    (Does::ZoomIn, &["bigger"]),
    (Does::ZoomOut, &["smaller"]),
    (Does::FullScreen, &["go full screen", "fullscreen"]),
    (Does::PlayPause, &["play", "pause", "play pause", "resume", "pause video", "play video"]),
    (Does::NextTrack, &["next song", "skip", "skip song"]),
    (Does::PreviousTrack, &["previous song", "last song"]),
    (Does::NextSlide, &["next slide", "next page", "page down"]),
    (Does::PreviousSlide, &["previous slide", "previous page", "page up"]),
    (Does::Mute, &["unmute", "mute sound"]),
    (Does::VolumeUp, &["louder", "turn it up", "turn volume up", "raise volume"]),
    (Does::VolumeDown, &["quieter", "turn it down", "turn volume down", "lower volume"]),
    (Does::SnapLeft, &["window left"]),
    (Does::SnapRight, &["window right"]),
    (Does::Maximize, &["maximize window"]),
    (Does::Minimize, &["minimize window"]),
    (Does::NextScreen, &["next monitor", "other screen"]),
    (Does::NextDesktop, &["desktop right"]),
    (Does::PreviousDesktop, &["last desktop", "desktop left"]),
    (Does::Carry, &["move window"]),
    (Does::Laser, &["laser", "laser pointer"]),
    (Does::Keyboard, &["keyboard", "open keyboard"]),
    (Does::Middle, &["center pointer", "pointer to center"]),
    (Does::Emoji, &["emoji", "emojis", "open emoji panel"]),
    (Does::ClipboardHistory, &["clipboard", "open clipboard history"]),
    (Does::ReadAloud, &["read this", "read it", "read this aloud", "read"]),
];

/// Never by voice: it takes something away, or it is a person's own keys and
/// may do anything, or it would only begin listening again.
const NEVER: [Does; 13] = [
    Does::Erase,
    Does::Cut,
    Does::Speak,
    Does::SayCommand,
    Does::Nothing,
    Does::Shortcut1,
    Does::Shortcut2,
    Does::Shortcut3,
    Does::Shortcut4,
    Does::Shortcut5,
    Does::Shortcut6,
    Does::Shortcut7,
    Does::Shortcut8,
];

/// Programs with these in their name are left alone.
const HARMFUL: [&str; 9] =
    ["uninstall", "remove", "delete", "shut down", "shutdown", "restart", "sign out", "log off", "reset"];

/// Makers, who are left out when a program is asked for.
const MAKERS: [&str; 5] = ["google", "microsoft", "mozilla", "adobe", "apple"];

/// Words people put around what they want.
const BEFORE: [&str; 12] = [
    "please",
    "can you",
    "could you",
    "would you",
    "will you",
    "hey",
    "okay",
    "ok",
    "um",
    "uh",
    "now",
    "just",
];
const AFTER: [&str; 5] = ["please", "now", "for me", "thanks", "thank you"];
/// Words that start the name of a program.
const OPENS: [&str; 4] = ["open ", "start ", "launch ", "run "];

/// Lower case, no punctuation, no "the" and no words around it.
#[must_use]
pub fn plain(heard: &str) -> String {
    let lower = heard.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty() && !matches!(*word, "the" | "a" | "an" | "my"))
        .collect();
    let mut text = words.join(" ");
    let around = |text: &str| -> Option<String> {
        let front = BEFORE.iter().find_map(|word| text.strip_prefix(word)?.strip_prefix(' '));
        let back = AFTER.iter().find_map(|word| text.strip_suffix(word)?.strip_suffix(' '));
        front.or(back).map(str::to_owned)
    };
    while let Some(less) = around(&text) {
        text = less;
    }
    text
}

/// Commands for the model to expect. Without them "open Chrome" is easily
/// written as one word that means nothing. Program names that no longer fit
/// are left out, and the last words are the ones the model surely keeps.
#[must_use]
pub fn command_hint(programs: &[&str]) -> String {
    let mut hint = String::from("Voice commands:");
    for name in programs {
        if hint.len() + name.len() > HINT {
            break;
        }
        if !HARMFUL.iter().any(|word| name.to_lowercase().contains(word)) {
            hint.push_str(" open ");
            hint.push_str(name);
            hint.push(',');
        }
    }
    hint.push_str(" close tab, volume down, full screen, go back, next desktop, read aloud.");
    hint
}

/// Letters of program names in that hint.
const HINT: usize = 400;

/// What was meant by what was heard, with these programs to choose from.
#[must_use]
pub fn understand(heard: &str, programs: &[&str]) -> Meant {
    let said = plain(heard);
    if said.is_empty() {
        return Meant::Unsure;
    }
    let squashed = squash(&said);
    let mut found: Vec<(f32, Meant)> = Vec::new();
    for does in Does::ALL.into_iter().filter(|does| !NEVER.contains(does)) {
        let others = OTHER_WORDS.iter().find(|(d, _)| *d == does).map_or(&[][..], |(_, words)| words);
        let best = std::iter::once(does.name())
            .chain(others.iter().copied())
            .map(|words| alike(&squashed, &squash(&plain(words))))
            .fold(0.0, f32::max);
        found.push((best, Meant::Action(does)));
    }
    if let Some(wanted) = OPENS.iter().find_map(|verb| said.strip_prefix(verb)) {
        for (i, name) in programs.iter().enumerate() {
            found.push((program(wanted, name), Meant::Program(i)));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    match found.as_slice() {
        [(score, meant), rest @ ..]
            if *score >= ALIKE && rest.first().is_none_or(|r| score - r.0 >= CLEAR) =>
        {
            *meant
        }
        _ => Meant::Unsure,
    }
}

/// How well what was asked for fits the name of a program.
fn program(wanted: &str, name: &str) -> f32 {
    let name = plain(name);
    if HARMFUL.iter().any(|word| name.contains(word)) {
        return 0.0;
    }
    let bare: Vec<&str> = name.split(' ').filter(|word| !MAKERS.contains(word)).collect();
    let whole = alike(&squash(wanted), &squash(&name));
    // Without its maker it counts for a hair less than a full name.
    let short = alike(&squash(wanted), &bare.concat()) * 0.98;
    // "code" for "visual studio code": weaker, and two such are not sure.
    let part = if format!(" {name} ").contains(&format!(" {wanted} ")) { 0.85 } else { 0.0 };
    whole.max(short).max(part)
}

fn squash(words: &str) -> String {
    words.chars().filter(|c| !c.is_whitespace()).collect()
}

/// 1 for the same words, less for every letter that differs.
fn alike(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 0.0;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = i;
        let mut left = i + 1;
        for (y, above) in b.iter().zip(row.iter_mut().skip(1)) {
            left = (corner + usize::from(x != y)).min(left + 1).min(*above + 1);
            corner = std::mem::replace(above, left);
        }
    }
    let differ = if b.is_empty() { a.len() } else { row.last().copied().unwrap_or(longest) };
    1.0 - differ as f32 / longest as f32
}

/// What to do with words that were said to be typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dictation {
    /// Type this. A `\n` is a new line.
    Type(String),
    /// Take back what was typed last.
    ScratchLast,
    /// Type nothing.
    Nothing,
}

/// Sounds that are not words.
const FILLERS: [&str; 6] = ["um", "uh", "umm", "uhh", "uhm", "erm"];

/// Acts on "new line", "new paragraph" and "scratch that", and leaves out
/// sounds such as "um" when asked to.
///
/// A new line counts only when it is set off by a pause, which the model
/// writes as punctuation, so "a new line of shoes" is typed as it is.
#[must_use]
pub fn dictation(words: &str, drop_fillers: bool) -> Dictation {
    let said = plain_words(words);
    if said == "scratch that" {
        return Dictation::ScratchLast;
    }
    if said.ends_with(" scratch that") {
        return Dictation::Nothing;
    }
    let bare = |word: &str| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let stops = |word: &str| word.ends_with(['.', ',', '!', '?', ';', ':', '।']);
    let mut all: Vec<String> = Vec::new();
    let mut capital = false;
    for word in words.split_whitespace() {
        if drop_fillers && FILLERS.contains(&bare(word).as_str()) {
            // "Um, hello" becomes "Hello".
            capital |= word.starts_with(char::is_uppercase);
            continue;
        }
        let mut word = word.to_owned();
        if std::mem::take(&mut capital) {
            let mut letters = word.chars();
            word = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
        }
        all.push(word);
    }
    let mut out = String::new();
    let mut set_off = true;
    let mut rest = all.as_slice();
    while let [word, tail @ ..] = rest {
        if set_off
            && bare(word) == "new"
            && !stops(word)
            && let [next, after @ ..] = tail
            && (stops(next) || after.is_empty())
            && matches!(bare(next).as_str(), "line" | "paragraph")
        {
            // The pause before it was written as a comma, which goes.
            out.truncate(out.trim_end_matches([' ', ',', ';', ':']).len());
            out.push_str(if bare(next) == "line" { "\n" } else { "\n\n" });
            rest = after;
            continue;
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push(' ');
        }
        out.push_str(word);
        set_off = stops(word);
        rest = tail;
    }
    if out.is_empty() {
        return Dictation::Nothing;
    }
    // A space, so that the next sentence does not stick to this one.
    if !out.ends_with('\n') {
        out.push(' ');
    }
    Dictation::Type(out)
}

/// Lower case words and nothing else.
fn plain_words(words: &str) -> String {
    let lower = words.to_lowercase();
    lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictation_acts_on_what_was_set_off_by_a_pause() {
        let typed = |text: &str| Dictation::Type(text.to_owned());
        for (heard, then) in [
            ("Hello. New line. World.", typed("Hello.\nWorld. ")),
            ("Dear Sam, new paragraph, thank you.", typed("Dear Sam\n\nthank you. ")),
            ("New line.", typed("\n")),
            ("We sell a new line of shoes.", typed("We sell a new line of shoes. ")),
            ("Start a new line.", typed("Start a new line. ")),
            ("Scratch that.", Dictation::ScratchLast),
            ("No, I mean, scratch that.", Dictation::Nothing),
            ("Do not scratch that car.", typed("Do not scratch that car. ")),
            ("Um, the uh number is, um, ten.", typed("The number is, ten. ")),
            ("Umm.", Dictation::Nothing),
            ("The umbrella, ermine and hum.", typed("The umbrella, ermine and hum. ")),
        ] {
            assert_eq!(dictation(heard, true), then, "{heard:?}");
        }
        assert_eq!(dictation("Um, yes.", false), typed("Um, yes. "));
    }

    const PROGRAMS: [&str; 10] = [
        "Google Chrome",
        "Chrome Remote Desktop",
        "Microsoft Edge",
        "Notepad",
        "Visual Studio Code",
        "Android Studio",
        "OBS Studio",
        "VLC media player",
        "Spotify",
        "Uninstall Spotify",
    ];

    fn said(heard: &str) -> Meant {
        understand(heard, &PROGRAMS)
    }

    #[test]
    fn right_ones_are_done() {
        for (heard, does) in [
            ("Close tab.", Does::CloseTab),
            ("Volume down", Does::VolumeDown),
            ("Full screen.", Does::FullScreen),
            ("Go back.", Does::Back),
            ("Next desktop.", Does::NextDesktop),
            ("Can you close the tab, please?", Does::CloseTab),
            ("Please mute.", Does::Mute),
            ("Show the desktop", Does::Desktop),
            ("Read this aloud.", Does::ReadAloud),
            ("Open emoji panel", Does::Emoji),
            ("New tab", Does::NewTab),
            ("Next tab", Does::NextTab),
            ("Screen shot.", Does::Screenshot),
            ("Fullscreen", Does::FullScreen),
        ] {
            assert_eq!(said(heard), Meant::Action(does), "{heard:?}");
        }
        for (heard, name) in [
            ("Open Chrome.", "Google Chrome"),
            ("Please open the Notepad", "Notepad"),
            ("Open note pad.", "Notepad"),
            ("Launch VLC media player", "VLC media player"),
            ("Open code", "Visual Studio Code"),
            ("open Edge please", "Microsoft Edge"),
            ("Start Spotify", "Spotify"),
        ] {
            assert_eq!(
                said(heard),
                Meant::Program(PROGRAMS.iter().position(|p| *p == name).unwrap()),
                "{heard:?}"
            );
        }
    }

    #[test]
    fn small_mishearings_are_forgiven() {
        assert_eq!(said("Close tabs."), Meant::Action(Does::CloseTab));
        assert_eq!(said("Volume town."), Meant::Action(Does::VolumeDown));
        assert_eq!(said("Refresh the page"), Meant::Action(Does::Refresh));
        assert_eq!(said("Open crome"), Meant::Program(0));
        assert_eq!(said("Open spotifi."), Meant::Program(8));
    }

    #[test]
    fn anything_else_does_nothing() {
        for heard in [
            "",
            "Thank you.",
            "I will close the tab later.",
            "What is the volume of a cube?",
            "Shut down the computer.",
            "Delete everything.",
            "Sign out.",
            "Erase.",
            "Cut.",
            "Shortcut 1.",
            "Type rm minus rf.",
            "Run format c",
            "Open the pod bay doors.",
            "Uninstall Spotify",
            "Open uninstall Spotify",
            "Open studio",
            "Close.",
            "Volume.",
            "Next.",
            "Chrome",
        ] {
            assert_eq!(said(heard), Meant::Unsure, "{heard:?}");
        }
        // Two programs of the same name are never guessed between.
        assert_eq!(understand("open paint", &["Paint", "Paint"]), Meant::Unsure);
    }
}
