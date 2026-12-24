//! Global keyboard shortcuts and the hints shown while the Ctrl (Cmd on macOS) key is held down.
//!
//! `classify` maps a keystroke to a `Shortcut` (pure, tested); `Explorer::run_shortcut` performs it. The sidebar and the palette
//! trigger show the key chips only while the modifier is held (`State.mod_held`, fed by the window's modifiers-changed event).
use super::{
    div, palette_view, px, rgb, Context, Div, Explorer, FontWeight, ParentElement, Styled, View,
    Window, BG, BORDER, NAV, TEXT2,
};
use gpui::Keystroke;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Palette,
    Inspector,
    Sidebar,
    Docs,
    Goto(View),
}

/// The modifier's name on this platform.
pub fn mod_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

/// A chip label such as `Ctrl+K`.
pub fn chord(rest: &str) -> String {
    format!("{}+{rest}", mod_name())
}

fn has_mod(ks: &Keystroke) -> bool {
    ks.modifiers.control || ks.modifiers.platform
}

/// Map a keystroke to a global shortcut. Ctrl/Cmd+1…6 open the sidebar entries in order, Ctrl/Cmd+, opens Settings.
pub fn classify(ks: &Keystroke) -> Option<Shortcut> {
    if !has_mod(ks) || ks.modifiers.alt {
        return None;
    }
    if ks.modifiers.shift {
        return match ks.key.as_str() {
            "i" => Some(Shortcut::Inspector),
            "d" => Some(Shortcut::Docs),
            _ => None,
        };
    }
    match ks.key.as_str() {
        "k" => Some(Shortcut::Palette),
        "b" => Some(Shortcut::Sidebar),
        "," => Some(Shortcut::Goto(View::Settings)),
        d => d
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| NAV.get(i))
            .map(|(v, _, _)| Shortcut::Goto(*v)),
    }
}

/// A small key chip.
pub fn keycap(text: impl Into<gpui::SharedString>) -> Div {
    div()
        .px(px(5.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(BG))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT2))
        .child(text.into())
}

impl Explorer {
    pub(crate) fn run_shortcut(
        &mut self,
        s: Shortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match s {
            Shortcut::Palette => self.toggle_palette(window, cx),
            Shortcut::Inspector => self.inspector_cycle(),
            Shortcut::Sidebar => self.toggle_sidebar(),
            Shortcut::Docs => cx.open_url(palette_view::DOCS_URL),
            Shortcut::Goto(view) => {
                self.close_palette(window);
                self.view = view;
            }
        }
        cx.notify();
    }

    /// The hint shown beside a sidebar entry while the modifier is held.
    pub(crate) fn nav_hint(&self, view: View) -> Option<Div> {
        if !self.x.mod_held {
            return None;
        }
        let key = if view == View::Settings {
            ",".to_string()
        } else {
            (NAV.iter().position(|(v, _, _)| *v == view)? + 1).to_string()
        };
        // The 56px rail only has room for the key itself; the wide sidebar spells out the chord.
        Some(keycap(if self.x.rail { key } else { chord(&key) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Modifiers;

    fn ks(key: &str, shift: bool) -> Keystroke {
        Keystroke {
            modifiers: Modifiers {
                control: true,
                shift,
                ..Default::default()
            },
            key: key.into(),
            key_char: None,
        }
    }

    #[test]
    fn digits_open_sidebar_entries() {
        assert_eq!(
            classify(&ks("1", false)),
            Some(Shortcut::Goto(View::Dashboard))
        );
        assert_eq!(classify(&ks("4", false)), Some(Shortcut::Goto(View::Aql)));
        assert_eq!(
            classify(&ks("6", false)),
            Some(Shortcut::Goto(View::Servers))
        );
        assert_eq!(classify(&ks("7", false)), None);
        assert_eq!(classify(&ks("0", false)), None);
    }

    #[test]
    fn named_shortcuts() {
        assert_eq!(classify(&ks("k", false)), Some(Shortcut::Palette));
        assert_eq!(classify(&ks("b", false)), Some(Shortcut::Sidebar));
        assert_eq!(
            classify(&ks(",", false)),
            Some(Shortcut::Goto(View::Settings))
        );
        assert_eq!(classify(&ks("i", true)), Some(Shortcut::Inspector));
        assert_eq!(classify(&ks("d", true)), Some(Shortcut::Docs));
        assert_eq!(classify(&ks("k", true)), None);
    }

    #[test]
    fn plain_keys_are_not_shortcuts() {
        let plain = Keystroke {
            modifiers: Modifiers::default(),
            key: "k".into(),
            key_char: None,
        };
        assert_eq!(classify(&plain), None);
    }

    #[test]
    fn chord_names_the_platform_modifier() {
        assert_eq!(chord("K"), format!("{}+K", mod_name()));
    }
}
