//! The app's icons: the Tauri app's line icons (`src/components/*Icon.vue`), copied as static SVGs into `assets/icons/` and embedded in
//! the binary. They are drawn as masks, so `currentColor` takes the element's text colour.
use gpui::{rgb, svg, AssetSource, Pixels, SharedString, Styled, Svg};
use std::borrow::Cow;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        /// Every embedded icon name (file stem under `assets/icons/`).
        pub const NAMES: &[&str] = &[$($name),*];

        fn bytes(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("icons/", $name, ".svg") => Some(include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice()),)*
                _ => None,
            }
        }
    };
}

icons!(
    "arrow-left", "book", "check", "clock", "compass", "dashboard", "database", "docs", "document", "download", "filter", "format", "key", "lock",
    "logo", "paths", "pencil", "play", "plug", "plus-circle", "query", "refresh", "save", "search", "server", "settings", "share", "sidebar", "sparkle",
    "star", "star-filled", "template", "trash",
);

/// Serves the embedded icons to GPUI's `svg()` element.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(bytes(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let all = NAMES.iter().map(|n| SharedString::from(format!("icons/{n}.svg")));
        Ok(all.filter(|p| p.starts_with(path)).collect())
    }
}

/// An icon of `size` pixels in `colour` (0xRRGGBB). Svg elements do not inherit the text colour, so it is always given.
pub fn icon(name: &str, size: Pixels, colour: u32) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(size).flex_none().text_color(rgb(colour))
}

/// Labels that start with the key as a whole word get that icon ("Saved (0)" is not "Save"); first match wins; the Tauri app puts the same icon on the same action.
const LABEL_ICONS: &[(&str, &str)] = &[
    ("Save query", "save"),
    ("Saving", "save"),
    ("Save", "save"),
    ("Unset default", "star-filled"),
    ("Set default", "star"),
    ("Confirm delete", "trash"),
    ("Delete", "trash"),
    ("Deleting", "trash"),
    ("Refresh", "refresh"),
    ("Reload", "refresh"),
    ("Retry", "refresh"),
    ("Format", "format"),
    ("Run", "play"),
    ("Execute", "play"),
    ("Test", "plug"),
    ("Running", "play"),
    ("Creating", "plus-circle"),
    ("Restoring", "clock"),
    ("Edit", "pencil"),
    ("Export", "download"),
    ("Filter", "filter"),
    ("Add Server", "plus-circle"),
    ("Create", "plus-circle"),
    ("Restore", "clock"),
    ("View latest version", "clock"),
];

/// The default leading icon of a button with this label, if it has one. `Use` is matched exactly so "Use …" prose is untouched.
pub fn icon_for_label(label: &str) -> Option<&'static str> {
    if label == "Use" {
        return Some("check");
    }
    LABEL_ICONS
        .iter()
        .find(|(prefix, _)| label.strip_prefix(prefix).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphabetic())))
        .map(|(_, icon)| *icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_icon_is_embedded_and_every_file_is_listed() {
        for n in NAMES {
            assert!(bytes(&format!("icons/{n}.svg")).is_some(), "{n}");
        }
        let mut on_disk: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons")).unwrap().map(|e| e.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned()).collect();
        on_disk.sort();
        let mut listed: Vec<String> = NAMES.iter().map(|s| s.to_string()).collect();
        listed.sort();
        assert_eq!(on_disk, listed);
    }

    #[test]
    fn icons_draw_with_the_current_colour_only() {
        for n in NAMES {
            let s = String::from_utf8(bytes(&format!("icons/{n}.svg")).unwrap().to_vec()).unwrap();
            assert!(s.contains("currentColor"), "{n}");
            assert!(s.contains("<svg"), "{n}");
        }
    }

    #[test]
    fn unknown_icons_are_not_served() {
        assert!(Assets.load("icons/nope.svg").unwrap().is_none());
        assert_eq!(Assets.list("icons/").unwrap().len(), NAMES.len());
    }

    #[test]
    fn button_labels_map_to_listed_icons() {
        assert!(LABEL_ICONS.iter().all(|(_, i)| NAMES.contains(i)));
        assert_eq!(icon_for_label("Save query"), Some("save"));
        assert_eq!(icon_for_label("Saving…"), Some("save"));
        assert_eq!(icon_for_label("Run (Ctrl+Enter)"), Some("play"));
        assert_eq!(icon_for_label("Unset default"), Some("star-filled"));
        assert_eq!(icon_for_label("Use"), Some("check"));
        assert_eq!(icon_for_label("Saved (0)"), None);
        assert_eq!(icon_for_label("Cancel"), None);
        assert_eq!(icon_for_label("JSON"), None);
    }
}
