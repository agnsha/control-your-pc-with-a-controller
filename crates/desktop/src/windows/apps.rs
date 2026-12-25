//! Every app on this PC, to open one by its name.

use std::path::PathBuf;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderItem,
    SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::Result;

/// The apps of the Start menu, those of the Windows store too, by name, each
/// with what `open_file` opens. Slow, so not for a thread that may not wait.
#[must_use]
pub fn start_menu_apps() -> Vec<(String, PathBuf)> {
    let mut all = Vec::new();
    // SAFETY: COM begins and ends here on this thread, around its only use.
    unsafe {
        let began = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if gather(&mut all).is_err() {
            // Then there are only the ones found so far.
        }
        if began {
            CoUninitialize();
        }
    }
    all.sort_by_key(|(name, _)| name.to_lowercase());
    all.dedup_by_key(|(name, _)| name.to_lowercase());
    all
}

/// # Safety
/// COM is ready on this thread.
unsafe fn gather(all: &mut Vec<(String, PathBuf)>) -> Result<()> {
    // SAFETY: as promised. What is returned is owned by the values here.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            items.Next(&mut next, None)?;
            let [Some(item)] = next else { return Ok(()) };
            let (Ok(name), Ok(id)) =
                (text(&item, SIGDN_NORMALDISPLAY), text(&item, SIGDN_PARENTRELATIVEPARSING))
            else {
                continue;
            };
            let lower = name.to_lowercase();
            // Pages on the web are in there too.
            if !["uninstall", "remove "].iter().any(|not| lower.contains(not)) && !id.contains("://") {
                all.push((name, PathBuf::from(format!(r"shell:AppsFolder\{id}"))));
            }
        }
    }
}

/// # Safety
/// COM is ready on this thread.
unsafe fn text(item: &IShellItem, which: SIGDN) -> Result<String> {
    // SAFETY: Windows gives a string that ends with a zero and is given back.
    unsafe {
        let text = item.GetDisplayName(which)?;
        let own = text.to_string();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        Ok(own?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_menu_has_programs_and_nothing_that_removes_one() {
        let all = start_menu_apps();
        assert!(!all.is_empty());
        assert!(all.iter().all(|(name, _)| !name.is_empty() && !name.to_lowercase().contains("uninstall")));
        assert!(all.is_sorted_by_key(|(name, _)| name.to_lowercase()));
    }

    #[test]
    #[ignore = "opens the calculator"]
    fn an_app_of_the_store_opens() {
        let began = std::time::Instant::now();
        let all = start_menu_apps();
        println!("{} apps in {:?}", all.len(), began.elapsed());
        let (_, app) = all.iter().find(|(name, _)| name == "Calculator").unwrap();
        crate::open_file(app);
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}
