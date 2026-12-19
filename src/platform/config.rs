//! Persistent user configuration stored under the XDG config directory.

use std::path::{Path, PathBuf};

use gtk4::glib;

fn config_dir() -> PathBuf {
    glib::user_config_dir().join("stash")
}

/// Path of the file that stores the hotkey combination.
pub fn hotkey_path() -> PathBuf {
    config_dir().join("hotkey")
}

/// Load a hotkey from `path`, if the file exists and is non-empty.
pub fn load_hotkey_from(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// Persist a hotkey to `path`, creating the parent directory if needed.
pub fn save_hotkey_to(path: &Path, spec: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, spec.trim())
}

/// Load the saved hotkey combination.
pub fn load_hotkey() -> Option<String> {
    load_hotkey_from(&hotkey_path())
}

/// Persist the hotkey combination.
pub fn save_hotkey(spec: &str) -> std::io::Result<()> {
    save_hotkey_to(&hotkey_path(), spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_hotkey_through_file() {
        let dir = std::env::temp_dir().join("stash_config_test");
        let path = dir.join("hotkey");
        let _ = std::fs::remove_file(&path);

        save_hotkey_to(&path, "  Ctrl+Alt+D \n").unwrap();
        assert_eq!(load_hotkey_from(&path).as_deref(), Some("Ctrl+Alt+D"));

        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn missing_file_is_none() {
        assert!(load_hotkey_from(Path::new("/definitely/not/here/stash")).is_none());
    }
}
