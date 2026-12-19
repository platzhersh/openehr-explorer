//! EHR Browser: the structured Filters form (`EhrFilterModal.vue`), removable filter chips and the search history.
//! The pure parts (`Tri`, `criteria_from_form`, `without_chip`, `push_history`) live in `search.rs` and are unit-tested there.

use super::{
    btn, div, is_inspector_shortcut, px, rgb, search, Context, Div, ElementId, Explorer, Field,
    FontWeight, InteractiveElement, KeyDownEvent, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, BG3, BORDER, MUTED, PRIMARY, SURFACE, TEXT, TEXT2,
};
use crate::search::{Criteria, Tri};

pub struct FilterForm {
    /// EHR id prefix, subject id, subject namespace, system id.
    pub fields: Vec<Field>,
    pub modifiable: Tri,
    pub has_compositions: Tri,
    pub has_directory: Tri,
    pub error: Option<SharedString>,
    pub help_open: bool,
}

const LABELS: [&str; 4] = [
    "EHR ID prefix",
    "Subject ID",
    "Subject namespace",
    "System ID",
];
const HINTS: [&str; 4] = [
    "e.g. fde80e0e",
    "Contains…",
    "Exact match, e.g. ch.ahv",
    "Exact match",
];

/// Shortcut syntax of the quick search box (the same table the Tauri modal folds away).
const SYNTAX: [(&str, &str); 9] = [
    ("fde80e0e", "EHR id prefix (a bare word)"),
    ("subject:P-123", "subject id contains"),
    ("namespace:ch.ahv", "subject namespace, exact"),
    ("system:local.org", "system id, exact"),
    ("modifiable:true", "modifiable (true / false)"),
    ("hasCompositions:true", "has at least one composition"),
    ("hasDirectory:false", "has / has no directory entries"),
    ("created-on:2026-03-12", "created on that day"),
    (
        "created-before: / created-after:",
        "date range (YYYY-MM-DD; not supported by every CDR)",
    ),
];

impl Explorer {
    pub fn open_filter_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let c = self
            .search
            .as_ref()
            .map(|s| s.criteria.clone())
            .unwrap_or_default();
        let seed = [
            c.ehr_id_prefix.clone(),
            c.subject_id.clone(),
            c.subject_namespace.clone(),
            c.system_id.clone(),
        ];
        let fields: Vec<Field> = (0..4)
            .map(|i| Field::new(cx, seed[i].as_deref().unwrap_or(""), false, HINTS[i]))
            .collect();
        fields[0].focus.focus(window);
        self.x.filter_form = Some(FilterForm {
            fields,
            modifiable: Tri::from_opt(c.modifiable),
            has_compositions: if c.has_compositions == Some(true) {
                Tri::Yes
            } else {
                Tri::Any
            },
            has_directory: Tri::from_opt(c.has_directory),
            error: None,
            help_open: false,
        });
        self.x.ehr_form = None;
        self.x.history_open = false;
    }

    fn filter_form_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if is_inspector_shortcut(ks) {
            return;
        }
        match ks.key.as_str() {
            "tab" => {
                if ks.modifiers.shift {
                    window.focus_prev()
                } else {
                    window.focus_next()
                }
                cx.notify();
                return;
            }
            "enter" => {
                self.apply_filter_form(cx);
                cx.notify();
                return;
            }
            "escape" => {
                self.x.filter_form = None;
                cx.notify();
                return;
            }
            _ => {}
        }
        let paste = Self::paste_for(ks, cx);
        let Some(form) = self.x.filter_form.as_mut() else {
            return;
        };
        if let Some(f) = form.fields.iter_mut().find(|f| f.focus.is_focused(window)) {
            f.handle_key(ks, paste);
            form.error = None;
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn apply_filter_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.x.filter_form.as_mut() else {
            return;
        };
        let texts = [
            form.fields[0].text.as_str(),
            form.fields[1].text.as_str(),
            form.fields[2].text.as_str(),
            form.fields[3].text.as_str(),
        ];
        match search::criteria_from_form(
            texts,
            form.modifiable,
            form.has_compositions,
            form.has_directory,
        ) {
            Ok(c) => {
                self.x.filter_form = None;
                self.analytics.track(
                    "ehr_searched",
                    Some(serde_json::json!({ "via": "filter_modal" })),
                );
                self.run_structured(c, cx);
            }
            Err(e) => form.error = Some(e.into()),
        }
    }

    /// Runs criteria that did not come from the text box: the box is emptied so it doesn't show a stale, out-of-sync string.
    fn run_structured(&mut self, c: Criteria, cx: &mut Context<Self>) {
        if let Some(f) = self.search_field.as_mut() {
            f.text.clear();
            f.cursor = 0;
        }
        self.x.history_open = false;
        if search::is_empty(&c) {
            self.clear_search();
        } else {
            self.run_criteria(c, None, cx);
        }
    }

    fn remove_chip(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(c) = self.search.as_ref().map(|s| s.criteria.clone()) else {
            return;
        };
        self.analytics.track(
            "ehr_searched",
            Some(serde_json::json!({ "via": "chip_removed" })),
        );
        self.run_structured(search::without_chip(&c, idx), cx);
    }

    fn pick_history(&mut self, raw: String, cx: &mut Context<Self>) {
        if let Some(f) = self.search_field.as_mut() {
            f.cursor = raw.chars().count();
            f.text = raw;
        }
        self.execute_search(cx);
    }

    fn tri_button(
        id: &'static str,
        value: Tri,
        allow_no: bool,
        apply: impl Fn(&mut Self, Tri) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .w(px(90.))
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(if value == Tri::Any { BORDER } else { PRIMARY }))
            .bg(rgb(if value == Tri::Any { SURFACE } else { BG3 }))
            .text_size(px(13.))
            .text_color(rgb(if value == Tri::Any { TEXT2 } else { PRIMARY }))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                apply(this, value.next(allow_no));
                cx.notify();
            }))
            .child(value.label())
    }

    pub fn filter_form_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(form) = self.x.filter_form.as_ref() else {
            return div();
        };
        let mut col = div()
            .flex_1()
            .p_6()
            .flex()
            .flex_col()
            .gap_3()
            .overflow_hidden()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.filter_form_key(ev, window, cx)
            }));
        col = col.child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(PRIMARY))
                .child("Filter EHRs"),
        );
        col = col.child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT))
                .child("Identity"),
        );
        for (i, f) in form.fields.iter().enumerate() {
            col = col.child(Self::labelled(
                LABELS[i],
                div().w(px(420.)).child(Self::input_box(
                    f,
                    ElementId::from(("filter-field", i)),
                    window,
                )),
            ));
        }
        let (m, hc, hd) = (form.modifiable, form.has_compositions, form.has_directory);
        let row = |label: &'static str, button: Stateful<Div>, hint: Option<&'static str>| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(190.))
                        .flex_none()
                        .text_size(px(13.))
                        .text_color(rgb(TEXT))
                        .child(label),
                )
                .child(button)
                .children(hint.map(|h| div().text_size(px(12.)).text_color(rgb(MUTED)).child(h)))
        };
        col = col
            .child(
                div()
                    .pt_2()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child("Status"),
            )
            .child(row(
                "Modifiable",
                Self::tri_button(
                    "filter-modifiable",
                    m,
                    true,
                    |this, v| {
                        if let Some(f) = this.x.filter_form.as_mut() {
                            f.modifiable = v;
                        }
                    },
                    cx,
                ),
                None,
            ))
            .child(row(
                "Has compositions",
                Self::tri_button(
                    "filter-has-comps",
                    hc,
                    false,
                    |this, v| {
                        if let Some(f) = this.x.filter_form.as_mut() {
                            f.has_compositions = v;
                        }
                    },
                    cx,
                ),
                Some("\"No\" isn't supported: AQL has no clean way to say it"),
            ))
            .child(row(
                "Has directory entries",
                Self::tri_button(
                    "filter-has-dir",
                    hd,
                    true,
                    |this, v| {
                        if let Some(f) = this.x.filter_form.as_mut() {
                            f.has_directory = v;
                        }
                    },
                    cx,
                ),
                Some("checks each matching EHR individually, so it can be slow on big result sets"),
            ))
            .children(
                form.error
                    .clone()
                    .map(|e| div().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(e)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(btn(
                        "filter-apply",
                        "Apply",
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.apply_filter_form(cx);
                            cx.notify();
                        }),
                    ))
                    .child(btn(
                        "filter-reset",
                        "Clear fields",
                        false,
                        cx.listener(|this, _, _, cx| {
                            if let Some(f) = this.x.filter_form.as_mut() {
                                for field in f.fields.iter_mut() {
                                    field.text.clear();
                                    field.cursor = 0;
                                }
                                (f.modifiable, f.has_compositions, f.has_directory, f.error) =
                                    (Tri::Any, Tri::Any, Tri::Any, None);
                            }
                            cx.notify();
                        }),
                    ))
                    .child(btn(
                        "filter-close",
                        "Close",
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.x.filter_form = None;
                            cx.notify();
                        }),
                    )),
            );
        let help_open = form.help_open;
        col = col.child(btn(
            "filter-syntax",
            if help_open {
                "Hide shortcut syntax"
            } else {
                "Show shortcut syntax for the quick search box"
            },
            false,
            cx.listener(|this, _, _, cx| {
                if let Some(f) = this.x.filter_form.as_mut() {
                    f.help_open = !f.help_open;
                }
                cx.notify();
            }),
        ));
        if help_open {
            let mut table = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_3()
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(SURFACE));
            for (syntax, meaning) in SYNTAX {
                table = table.child(
                    div()
                        .flex()
                        .gap_3()
                        .text_size(px(12.))
                        .child(
                            div()
                                .w(px(240.))
                                .font_family(super::MONO)
                                .text_color(rgb(PRIMARY))
                                .child(syntax),
                        )
                        .child(div().text_color(rgb(TEXT2)).child(meaning)),
                );
            }
            col = col.child(table);
        }
        col.child(Self::help("Tab moves between fields · Enter applies · Esc closes. Applying replaces the search box text with these filters (shown as chips)."))
    }

    /// "Filters" (opens the form) and, when there is a history, "History" (toggles the list of earlier searches).
    pub fn filter_buttons(&self, cx: &mut Context<Self>) -> Div {
        let active = self
            .search
            .as_ref()
            .map(|s| search::chips(&s.criteria).len())
            .unwrap_or(0);
        let label = if active > 0 {
            format!("Filters ({active})")
        } else {
            "Filters".to_string()
        };
        let mut row = div().flex().gap_2().child(btn(
            "ehr-filters",
            label,
            false,
            cx.listener(|this, _, window, cx| {
                this.open_filter_form(window, cx);
                cx.notify();
            }),
        ));
        if !self.x.history.is_empty() {
            row = row.child(btn(
                "ehr-history",
                "History",
                self.x.history_open,
                cx.listener(|this, _, _, cx| {
                    this.x.history_open = !this.x.history_open;
                    cx.notify();
                }),
            ));
        }
        row
    }

    /// Earlier searches of this session (newest first); a click runs it again.
    pub fn history_list(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.x.history_open || self.x.history.is_empty() {
            return None;
        }
        let mut list = div()
            .flex()
            .flex_col()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE));
        for (i, h) in self.x.history.iter().enumerate() {
            let raw = h.clone();
            list = list.child(
                div()
                    .id(("history", i))
                    .px_3()
                    .py_1()
                    .text_size(px(12.))
                    .text_color(rgb(TEXT))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(BG3)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pick_history(raw.clone(), cx);
                        cx.notify();
                    }))
                    .child(h.clone()),
            );
        }
        Some(list)
    }

    /// The active criteria as chips; clicking one removes that criterion and searches again with the rest.
    pub fn criteria_chips(&self, cx: &mut Context<Self>) -> Option<Div> {
        let chips = self
            .search
            .as_ref()
            .map(|s| search::chips(&s.criteria))
            .unwrap_or_default();
        if chips.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .children(chips.into_iter().enumerate().map(|(i, c)| {
                    div()
                        .id(("criteria-chip", i))
                        .px_2()
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .gap_1()
                        .rounded(px(11.))
                        .bg(rgb(BG3))
                        .text_size(px(11.))
                        .text_color(rgb(PRIMARY))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_chip(i, cx);
                            cx.notify();
                        }))
                        .child(c)
                        .child(div().text_color(rgb(MUTED)).child("×"))
                })),
        )
    }
}
