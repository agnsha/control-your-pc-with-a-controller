/// Folders that game shops put games into, in lower case.
const FOLDERS: [&str; 9] = [
    "\\steamapps\\common\\",
    "\\epic games\\",
    "\\riot games\\",
    "\\xboxgames\\",
    "\\gog galaxy\\games\\",
    "\\gog games\\",
    "\\ea games\\",
    "\\ubisoft game launcher\\games\\",
    "\\rockstar games\\",
];

/// The shops themselves, and Steam programs that are no games.
const NO_GAMES: [&str; 5] = [
    "\\epic games\\launcher\\",
    "\\rockstar games\\launcher\\",
    "\\riot games\\riot client\\",
    "\\steamapps\\common\\wallpaper_engine\\",
    "\\steamapps\\common\\steamvr\\",
];

/// Is the program at this path a game? Games read the controller themselves,
/// so the app has to stay out of their way.
#[must_use]
pub fn is_game(path: &str) -> bool {
    let path = path.replace('/', "\\").to_lowercase();
    let within = |folders: &[&str]| folders.iter().any(|f| path.contains(f));
    within(&FOLDERS) && !within(&NO_GAMES)
}

/// Programs that show videos, on a site or by themselves.
const VIDEO: [&str; 19] = [
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "arc.exe",
    "vlc.exe",
    "mpc-hc64.exe",
    "mpc-hc.exe",
    "mpc-be64.exe",
    "mpv.exe",
    "potplayermini64.exe",
    "potplayermini.exe",
    "wmplayer.exe",
    "microsoft.media.player.exe",
    "video.ui.exe",
    "netflix.exe",
    "primevideo.exe",
];

/// Does this program, by its file name in small letters, show videos? When
/// one of these fills the whole screen, it is most likely a video.
#[must_use]
pub fn is_video(program: &str) -> bool {
    VIDEO.contains(&program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_are_known_by_the_folder_they_are_in() {
        for game in [
            r"C:\Program Files (x86)\Steam\steamapps\common\Hades\Hades.exe",
            r"D:\SteamLibrary\SteamApps\common\ELDEN RING\Game\eldenring.exe",
            r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\Fortnite.exe",
            r"C:\Riot Games\VALORANT\live\VALORANT.exe",
            r"C:\XboxGames\Forza Horizon 5\Content\ForzaHorizon5.exe",
        ] {
            assert!(is_game(game), "{game}");
        }
        for other in [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Steam\steam.exe",
            r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
            r"C:\Windows\explorer.exe",
            "",
        ] {
            assert!(!is_game(other), "{other}");
        }
    }
}
