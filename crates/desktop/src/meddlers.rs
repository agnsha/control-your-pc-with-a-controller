/// Programs that also read controllers, by the name of their file, with what
/// to do about them.
const MEDDLERS: [(&str, &str); 5] = [
    ("ds4windows.exe", "DS4Windows is running. Please close it, or the controller works twice."),
    ("steam.exe", "Steam is running. If the pointer moves twice, quit Steam or switch off Steam Input."),
    ("rewasd.exe", "reWASD is running. Please close it, or the controller works twice."),
    ("betterjoyforcemu.exe", "BetterJoy is running. Please close it, or the controller works twice."),
    ("joyshockmapper.exe", "JoyShockMapper is running. Please close it, or the controller works twice."),
];

/// What to tell the person about the first of these programs that needs it.
/// The app never closes another program itself.
#[must_use]
pub fn meddler<'a>(running: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    let running: Vec<String> = running.into_iter().map(str::to_lowercase).collect();
    MEDDLERS.into_iter().find(|(file, _)| running.iter().any(|r| r == file)).map(|(_, advice)| advice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_that_gets_in_the_way_most_is_named() {
        assert_eq!(meddler(["explorer.exe", "notsteam.exe"]), None);
        assert!(meddler(["explorer.exe", "Steam.exe"]).unwrap().starts_with("Steam"));
        assert!(meddler(["steam.exe", "DS4Windows.exe"]).unwrap().starts_with("DS4Windows"));
    }
}
