//! The rules between the parts, checked on every build.
//!
//! Only the reader may use the controller library, only the sender may type
//! or click, and the brain may not reach a clock, chance or the outside.

#![allow(clippy::unwrap_used)] // Helpers of a test: a failure here fails the test.

use std::fs;
use std::path::{Path, PathBuf};

/// The parts that touch the system.
const SYSTEM: [&str; 5] = ["reader", "sender", "desktop", "targets", "hears"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every part: its name, its Cargo.toml and all of its own source.
fn parts() -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for group in ["crates", "apps"] {
        for entry in fs::read_dir(root().join(group)).unwrap() {
            let folder = entry.unwrap().path();
            let manifest = fs::read_to_string(folder.join("Cargo.toml")).unwrap();
            let mut source = String::new();
            read_all(&folder.join("src"), &mut source);
            found.push((folder.file_name().unwrap().to_string_lossy().into_owned(), manifest, source));
        }
    }
    assert!(found.len() > 8, "the parts were not found");
    found
}

fn read_all(folder: &Path, into: &mut String) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_all(&path, into);
        } else if ["tests.rs", "measure.rs"].iter().any(|test| path.ends_with(test)) {
            // Not a part of the app.
        } else if path.extension().is_some_and(|e| e == "rs") {
            read_file(&path, into);
        }
    }
}

/// Without its tests, which are not a part of the app.
fn read_file(path: &Path, into: &mut String) {
    let source = fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    into.push_str(source.split("#[cfg(test)]\nmod tests {").next().unwrap());
}

fn needs(manifest: &str) -> Vec<&str> {
    let (_, after) = manifest.split_once("[dependencies]").unwrap_or(("", ""));
    after
        .lines()
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split(['.', ' ', '=']).next())
        .filter(|name| !name.is_empty() && !name.starts_with('#'))
        .collect()
}

#[test]
fn only_the_reader_uses_the_controller_library() {
    for (name, manifest, _) in parts() {
        assert_eq!(needs(&manifest).contains(&"sdl3-sys"), name == "reader", "{name}");
    }
}

#[test]
fn only_parts_that_touch_the_system_talk_to_windows() {
    for (name, manifest, _) in parts() {
        let talks = manifest.lines().any(|line| line.starts_with("windows = "));
        assert!(!talks || SYSTEM.contains(&name.as_str()), "{name}");
    }
}

/// The one thing that is ever fetched is the voice model, by Windows' own
/// curl, when the person clicks the button for it. That is all in one file of
/// `hears`; nothing else may name an address or a way to get there.
#[test]
fn only_the_voice_model_download_goes_online() {
    let mut download = String::new();
    read_file(&root().join("crates/hears/src/get.rs"), &mut download);
    assert_eq!(download.matches("https://").count(), 1, "one address");
    for (name, _, mut source) in parts() {
        for way in ["std::net", "TcpStream", "UdpSocket", "WinHttp", "WinInet", "URLDownload", "Networking"] {
            assert!(!source.contains(way), "{name} uses {way}");
        }
        if name == "hears" {
            let all = source.len();
            source = source.replace(&download, "");
            assert!(source.len() < all, "the download was not found");
        }
        if name == "controller" {
            // A person's own shortcut may be an address, for their browser.
            for start in ["https://", "http://"] {
                source = source.replacen(&format!("strip_prefix(\"{start}\")"), "", 1);
            }
        }
        for way in ["curl", "https://", "http://"] {
            assert!(!source.contains(way), "{name} uses {way}");
        }
    }
}

#[test]
fn only_the_sender_can_type_or_click() {
    for (name, _, source) in parts() {
        for call in ["SendInput", "keybd_event", "mouse_event", "PostMessageW"] {
            assert!(name == "sender" || !source.contains(call), "{name} uses {call}");
        }
    }
}

#[test]
fn the_brain_knows_only_plain_data() {
    let (_, manifest, source) = parts().into_iter().find(|(name, ..)| name == "brain").unwrap();
    assert_eq!(needs(&manifest), ["model", "keys", "words"]);
    for outside in ["std::time", "std::fs", "std::net", "std::thread", "std::env", "rand", "unsafe"] {
        assert!(!source.contains(outside), "the brain uses {outside}");
    }
}

#[test]
fn unsafe_code_stays_in_the_parts_that_touch_the_system() {
    for (name, _, source) in parts() {
        let allowed = SYSTEM.contains(&name.as_str());
        assert!(allowed || !source.contains("allow(unsafe_code)"), "{name}");
    }
}
