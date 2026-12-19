//! The left sidebar: navigation, connection status and the collapse toggle. Collapsed, it is a 56px icon rail with hover labels
//! (Ctrl/Cmd+B, or the footer toggle; remembered in `gpui-ui.json`), like the Tauri app.
use super::{
    icons, px, rgb, App, Conn, Context, Div, Explorer, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString, Stateful,
    StatefulInteractiveElement, Styled, View, Window, div, ui_state, BG2, BG3, BORDER, MUTED, NAV, PRIMARY, SUCCESS, SURFACE_HOVER, TEXT2,
};
use gpui::{AnyView, AppContext as _};
use serde_json::json;

const WIDE: f32 = 240.0;
const RAIL: f32 = 56.0;

/// The hover label of a rail item.
struct RailTip(SharedString);

impl Render for RailTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().px_2().py_1().rounded(px(4.)).bg(rgb(BG3)).border_1().border_color(rgb(BORDER)).text_size(px(12.)).text_color(rgb(super::TEXT)).child(self.0.clone())
    }
}

fn rail_tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |_, cx| cx.new(|_| RailTip(text.clone())).into()
}

/// Ctrl/Cmd+B.
pub fn is_sidebar_shortcut(ks: &gpui::Keystroke) -> bool {
    (ks.modifiers.control || ks.modifiers.platform) && !ks.modifiers.shift && !ks.modifiers.alt && ks.key == "b"
}

impl Explorer {
    pub(crate) fn toggle_sidebar(&mut self) {
        self.x.rail = !self.x.rail;
        ui_state::save(&ui_state::UiState { sidebar_collapsed: self.x.rail });
    }

    fn nav_item(&self, label: &'static str, icon: &'static str, view: View, cx: &mut Context<Self>) -> Stateful<Div> {
        // The composition viewer is a screen inside EHR Browser (as in the Tauri app), not a tab of its own.
        let active = self.view == view || (view == View::Ehrs && matches!(self.view, View::Composition | View::Compose));
        let rail = self.x.rail;
        let colour = if active { PRIMARY } else { TEXT2 };
        let item = div()
            .id(label)
            .flex()
            .items_center()
            .h(px(38.))
            .px_3()
            .gap_3()
            .rounded(px(6.))
            .cursor_pointer()
            .text_size(px(14.))
            .text_color(rgb(colour))
            .bg(rgb(if active { BG3 } else { BG2 }))
            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view = view;
                this.analytics.track("view_opened", Some(json!({ "view": label })));
                cx.notify();
            }))
            .child(icons::icon(icon, px(18.), colour));
        if rail {
            item.justify_center().tooltip(rail_tip(label))
        } else {
            item.child(label)
        }
    }

    fn sidebar_status(&self) -> gpui::AnyElement {
        let (dot, text) = match &self.conn {
            Conn::Demo => (MUTED, SharedString::from("Demo data (no server)")),
            Conn::Connecting => (0xffd93d, SharedString::from("Connecting…")),
            Conn::Connected(d) => (SUCCESS, d.clone()),
            Conn::Failed(_) => (0xff7b7b, SharedString::from("Connection failed")),
        };
        let dot = div().size(px(8.)).flex_none().rounded_full().bg(rgb(dot));
        if self.x.rail {
            return div().id("rail-status").flex().justify_center().py_2().child(dot).tooltip(rail_tip(text)).into_any_element();
        }
        let version = if self.analytics.enabled() { "v0.10.3 · gpui · analytics on" } else { "v0.10.3 · gpui" };
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().items_center().gap_2().child(dot).child(div().text_size(px(12.)).text_color(rgb(TEXT2)).child(text)))
            .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(version))
            .into_any_element()
    }

    fn collapse_toggle(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let rail = self.x.rail;
        let tip = if rail { "Expand sidebar (Ctrl+B)" } else { "Collapse sidebar (Ctrl+B)" };
        let toggle = div()
            .id("sidebar-toggle")
            .flex()
            .items_center()
            .h(px(32.))
            .px_3()
            .gap_3()
            .rounded(px(6.))
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(rgb(MUTED))
            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_sidebar();
                cx.notify();
            }))
            .tooltip(rail_tip(tip))
            .child(icons::icon("sidebar", px(16.), MUTED));
        if rail { toggle.justify_center() } else { toggle.child("Collapse") }
    }

    pub(crate) fn sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let rail = self.x.rail;
        let mut nav = div().flex().flex_col().gap_1().p_3();
        for (view, label, icon) in NAV {
            nav = nav.child(self.nav_item(label, icon, view, cx));
        }
        let logo = if rail { "oE" } else { "openEHR Explorer" };
        let footer = div()
            .flex()
            .flex_col()
            .child(div().px_3().pb_1().flex().flex_col().gap_1().child(self.nav_item("Settings", "settings", View::Settings, cx)).child(self.collapse_toggle(cx)))
            .child(self.sidebar_status());
        let head = div().px_4().py_4().flex().when_rail(rail).text_size(px(17.)).font_weight(FontWeight::BOLD).text_color(rgb(PRIMARY)).child(logo);
        div()
            .w(px(if rail { RAIL } else { WIDE }))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .justify_between()
            .bg(rgb(BG2))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(div().flex().flex_col().child(head).child(nav))
            .child(footer)
    }
}

trait RailExt {
    fn when_rail(self, rail: bool) -> Self;
}

impl RailExt for Div {
    fn when_rail(self, rail: bool) -> Self {
        if rail { self.justify_center().px_0() } else { self }
    }
}
