//! Small UI preferences kept between launches (the Tauri app keeps these in localStorage): whether the sidebar is collapsed to the
//! icon rail. Stored next to the other config files as `gpui-ui.json`; a missing or unreadable file means the defaults.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default, Debug, PartialEq, Eq, Clone)]
pub struct UiState {
    #[serde(default)]
    pub sidebar_collapsed: bool,
}

pub fn path() -> PathBuf {
    crate::profiles::config_dir().join("gpui-ui.json")
}

pub fn load() -> UiState {
    load_from(&path())
}

pub fn save(state: &UiState) {
    save_to(&path(), state);
}

fn load_from(path: &Path) -> UiState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default()
}

/// A preference that cannot be saved is not worth interrupting the user for: the choice just lasts for this session.
fn save_to(path: &Path, state: &UiState) {
    if let Ok(data) = serde_json::to_string_pretty(state) {
        let _ = crate::profiles::write_atomic(path, &data, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("gpui-ui-{}-{name}.json", std::process::id()))
    }

    #[test]
    fn missing_or_broken_files_mean_defaults() {
        assert_eq!(load_from(&temp("missing")), UiState::default());
        let p = temp("broken");
        std::fs::write(&p, "not json").unwrap();
        assert_eq!(load_from(&p), UiState::default());
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn the_choice_round_trips() {
        let p = temp("roundtrip");
        save_to(
            &p,
            &UiState {
                sidebar_collapsed: true,
            },
        );
        assert!(load_from(&p).sidebar_collapsed);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn unknown_fields_from_newer_versions_are_ignored() {
        let p = temp("newer");
        std::fs::write(&p, r#"{"sidebar_collapsed":true,"palette_recent":["x"]}"#).unwrap();
        assert!(load_from(&p).sidebar_collapsed);
        std::fs::remove_file(p).unwrap();
    }
}
