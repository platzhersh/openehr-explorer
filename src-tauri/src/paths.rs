//! Single source of truth for where the app keeps its files.
//!
//! Resolution order for the base directory:
//! 1. `XDG_CONFIG_HOME` (any platform, if set and non-empty)
//! 2. `%APPDATA%` (Windows only)
//! 3. `$HOME/.config`
//! 4. relative `.config` (last resort)
//!
//! Before this module existed, Windows (where `HOME`/`XDG_CONFIG_HOME` are
//! normally unset) fell through to the relative `.config` of the working
//! directory. Data from those legacy locations is copied once, without
//! deleting the original, into the new directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const APP_DIR: &str = "openehr-explorer";

fn non_empty(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.is_empty())
}

fn resolve_base(
    xdg: Option<String>,
    appdata: Option<String>,
    home: Option<String>,
    windows: bool,
) -> PathBuf {
    if let Some(dir) = non_empty(xdg) {
        return PathBuf::from(dir);
    }
    if windows {
        if let Some(dir) = non_empty(appdata) {
            return PathBuf::from(dir);
        }
    }
    if let Some(home) = non_empty(home) {
        return PathBuf::from(home).join(".config");
    }
    PathBuf::from(".config")
}

/// The pre-refactor lookup, kept only to find data to migrate. Unlike
/// `resolve_base` it accepts an explicitly empty value, exactly as the old
/// code did, so data written under an empty `XDG_CONFIG_HOME` is still found.
fn legacy_base(xdg: Option<String>, home: Option<String>) -> PathBuf {
    if let Some(dir) = xdg {
        return PathBuf::from(dir);
    }
    if let Some(home) = home {
        return PathBuf::from(home).join(".config");
    }
    PathBuf::from(".config")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if !target.exists() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Copy `legacy` into `new` when `new` does not exist yet, and return the
/// directory to use. The copy goes to a staging sibling that is renamed into
/// place only once complete, so a failed migration never leaves a partial
/// `new` behind: the legacy dir stays in use and the next launch retries.
/// Never deletes the legacy dir.
fn migrate(legacy: &Path, new: &Path) -> PathBuf {
    if legacy == new || new.exists() || !legacy.is_dir() {
        return new.to_path_buf();
    }
    let mut staging_name = new.file_name().unwrap_or_default().to_os_string();
    staging_name.push(".migrating");
    let staging = new.with_file_name(staging_name);
    // A leftover staging dir must be gone before copying: `copy_dir` skips
    // files that already exist, so stale content would be published.
    if let Err(e) = fs::remove_dir_all(&staging) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("config migration: cannot clear {staging:?}, keeping legacy dir: {e}");
            return legacy.to_path_buf();
        }
    }
    match copy_dir(legacy, &staging).and_then(|()| fs::rename(&staging, new)) {
        Ok(()) => new.to_path_buf(),
        Err(e) => {
            eprintln!(
                "config migration from {legacy:?} to {new:?} failed, keeping legacy dir: {e}"
            );
            let _ = fs::remove_dir_all(&staging);
            legacy.to_path_buf()
        }
    }
}

/// Return the first candidate directory that exists or can be created.
///
/// Windows Store (MSIX) and locked-down setups can leave `%APPDATA%` unset or
/// unwritable; the old code swallowed the `create_dir_all` error and every
/// later write then failed with a bare "path not found (os error 3)".
///
/// A candidate that already holds saved profiles wins, so data written to a
/// fallback stays discoverable even if the preferred dir becomes creatable
/// later (profiles, credentials and the key all live in the same dir).
fn first_usable(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|p| p.join("profiles.json").is_file())
        .or_else(|| {
            candidates
                .iter()
                .find(|p| fs::create_dir_all(p).is_ok() && p.is_dir())
        })
        .cloned()
}

/// The app's config directory. Falls back to other per-user locations when the
/// preferred one cannot be created, so saving never depends on a bad env var.
pub fn config_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let var = |k: &str| std::env::var(k).ok();
        let new = resolve_base(
            var("XDG_CONFIG_HOME"),
            var("APPDATA"),
            var("HOME"),
            cfg!(windows),
        )
        .join(APP_DIR);
        let legacy = legacy_base(var("XDG_CONFIG_HOME"), var("HOME")).join(APP_DIR);
        let preferred = migrate(&legacy, &new);

        let mut candidates = vec![preferred.clone()];
        if cfg!(windows) {
            // Persistent per-user locations only: TEMP is purged by Windows,
            // which would silently lose saved profiles.
            for (key, sub) in [("LOCALAPPDATA", ""), ("USERPROFILE", "AppData/Roaming")] {
                if let Some(base) = non_empty(var(key)) {
                    candidates.push(PathBuf::from(base).join(sub).join(APP_DIR));
                }
            }
        }
        match first_usable(&candidates) {
            Some(dir) => {
                if dir != preferred {
                    eprintln!("config dir {preferred:?} unusable, falling back to {dir:?}");
                }
                dir
            }
            None => preferred,
        }
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn xdg_wins_everywhere() {
        assert_eq!(
            resolve_base(s("/x"), s("C:/a"), s("/h"), true),
            PathBuf::from("/x")
        );
        assert_eq!(
            resolve_base(s("/x"), None, s("/h"), false),
            PathBuf::from("/x")
        );
    }

    #[test]
    fn windows_uses_appdata_before_home() {
        assert_eq!(
            resolve_base(None, s("C:/Users/u/AppData/Roaming"), s("/h"), true),
            PathBuf::from("C:/Users/u/AppData/Roaming")
        );
    }

    #[test]
    fn unix_ignores_appdata() {
        assert_eq!(
            resolve_base(None, s("/ignored"), s("/home/u"), false),
            PathBuf::from("/home/u/.config")
        );
    }

    #[test]
    fn empty_values_and_last_resort() {
        assert_eq!(
            resolve_base(s(""), s(""), s(""), true),
            PathBuf::from(".config")
        );
    }

    #[test]
    fn first_usable_prefers_existing_data_then_first_creatable() {
        let root = std::env::temp_dir().join(format!("oe-usable-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let preferred = root.join("preferred");
        let fallback = root.join("fallback");
        // Nothing saved yet: the preferred dir wins.
        assert_eq!(
            first_usable(&[preferred.clone(), fallback.clone()]),
            Some(preferred.clone())
        );
        // Data saved in the fallback stays discoverable even though the
        // preferred dir is now creatable.
        fs::create_dir_all(&fallback).unwrap();
        fs::write(fallback.join("profiles.json"), "a").unwrap();
        assert_eq!(
            first_usable(&[preferred.clone(), fallback.clone()]),
            Some(fallback)
        );
        // A path under a regular file can't be created: skipped.
        let blocker = root.join("blocker");
        fs::write(&blocker, "x").unwrap();
        assert_eq!(
            first_usable(&[blocker.join("sub"), preferred.clone()]),
            Some(preferred)
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn migrate_copies_once_and_keeps_legacy() {
        let root = std::env::temp_dir().join(format!("oe-paths-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let legacy = root.join("legacy");
        let new = root.join("new");
        fs::create_dir_all(legacy.join("sub")).unwrap();
        fs::write(legacy.join("profiles.json"), "a").unwrap();
        fs::write(legacy.join("sub/x"), "b").unwrap();

        assert_eq!(migrate(&legacy, &new), new);
        assert_eq!(fs::read_to_string(new.join("profiles.json")).unwrap(), "a");
        assert_eq!(fs::read_to_string(new.join("sub/x")).unwrap(), "b");
        assert!(legacy.join("profiles.json").exists());

        // An existing new dir is never overwritten.
        fs::write(new.join("profiles.json"), "changed").unwrap();
        assert_eq!(migrate(&legacy, &new), new);
        assert_eq!(
            fs::read_to_string(new.join("profiles.json")).unwrap(),
            "changed"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn failed_migration_keeps_legacy_and_leaves_no_partial_dir() {
        let root = std::env::temp_dir().join(format!("oe-paths-fail-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let legacy = root.join("legacy");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("profiles.json"), "a").unwrap();
        // `new` lives under a regular file, so creating it must fail.
        fs::write(root.join("blocker"), "x").unwrap();
        let new = root.join("blocker").join("openehr-explorer");

        assert_eq!(migrate(&legacy, &new), legacy);
        assert!(!new.exists());
        assert!(legacy.join("profiles.json").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn uncleared_staging_falls_back_to_legacy() {
        let root = std::env::temp_dir().join(format!("oe-paths-stale-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let legacy = root.join("legacy");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("profiles.json"), "a").unwrap();
        let new = root.join("openehr-explorer");
        // A regular file where the staging dir should go cannot be cleared by
        // `remove_dir_all`, so the stale entry must never be published.
        let staging = root.join("openehr-explorer.migrating");
        fs::write(&staging, "stale").unwrap();

        assert_eq!(migrate(&legacy, &new), legacy);
        assert!(!new.exists());
        assert_eq!(fs::read_to_string(&staging).unwrap(), "stale");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_base_accepts_empty_xdg_like_the_old_code() {
        assert_eq!(legacy_base(s(""), s("/h")), PathBuf::from(""));
        assert_eq!(legacy_base(None, s("/h")), PathBuf::from("/h/.config"));
        assert_eq!(legacy_base(None, None), PathBuf::from(".config"));
    }
}
