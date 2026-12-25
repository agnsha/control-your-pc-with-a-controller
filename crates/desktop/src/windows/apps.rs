//! The programs in the Start menu, to open one by its name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How deep the folders of the Start menu are looked through.
const DEEPEST: u8 = 4;

/// Every program in the Start menu, by name. Reads folders, so not for a
/// thread that may not wait.
#[must_use]
pub fn start_menu_apps() -> Vec<(String, PathBuf)> {
    let mut all = BTreeMap::new();
    for place in ["ProgramData", "APPDATA"] {
        if let Some(root) = std::env::var_os(place) {
            gather(&Path::new(&root).join(r"Microsoft\Windows\Start Menu\Programs"), DEEPEST, &mut all);
        }
    }
    all.into_values().collect()
}

fn gather(folder: &Path, deeper: u8, all: &mut BTreeMap<String, (String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            if deeper > 0 {
                gather(&path, deeper - 1, all);
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            && let Some(name) = path.file_stem().and_then(|name| name.to_str())
            && !["uninstall", "remove "].iter().any(|not| name.to_lowercase().contains(not))
        {
            all.insert(name.to_lowercase(), (name.to_owned(), path.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_menu_has_programs_and_nothing_that_removes_one() {
        let all = start_menu_apps();
        assert!(!all.is_empty());
        assert!(all.iter().all(|(name, path)| path.is_file() && !name.to_lowercase().contains("uninstall")));
    }
}
