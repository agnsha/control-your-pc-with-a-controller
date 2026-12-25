/// Programs that also read controllers, by the name of their file, with what
/// to do about them.
const MEDDLERS: [(&str, &str, &str); 4] = [
    ("ds4windows.exe", "DS4Windows is running", TWICE),
    ("rewasd.exe", "reWASD is running", TWICE),
    ("betterjoyforcemu.exe", "BetterJoy is running", TWICE),
    ("joyshockmapper.exe", "JoyShockMapper is running", TWICE),
];

const TWICE: &str = "Please close it, or the controller works twice.";

/// What to tell the person about the first of these programs that needs it: a
/// title, and what to do. The app never closes another program itself.
#[must_use]
pub fn meddler<'a>(running: impl IntoIterator<Item = &'a str>) -> Option<(&'static str, &'static str)> {
    let running: Vec<String> = running.into_iter().map(str::to_lowercase).collect();
    MEDDLERS
        .into_iter()
        .find(|(file, ..)| running.iter().any(|r| r == file))
        .map(|(_, title, says)| (title, says))
}

/// Steam reads controllers as well, but only some people have it take them on
/// the desktop too.
#[must_use]
pub fn is_steam_there<'a>(running: impl IntoIterator<Item = &'a str>) -> bool {
    running.into_iter().any(|file| file.eq_ignore_ascii_case("steam.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_that_gets_in_the_way_most_is_named() {
        assert_eq!(meddler(["explorer.exe", "notsteam.exe"]), None);
        assert!(is_steam_there(["explorer.exe", "Steam.exe"]) && !is_steam_there(["notsteam.exe"]));
        assert_eq!(meddler(["Steam.exe"]), None);
        assert!(meddler(["steam.exe", "DS4Windows.exe"]).unwrap().0.starts_with("DS4Windows"));
    }
}
