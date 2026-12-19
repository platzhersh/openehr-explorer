//! EHR detail: the reconstructed *Contributions* list and the Contribution viewer (`EhrBrowser.vue` / `ContributionViewer.vue`).
//! Pure logic is in `contributions.rs`; the (many) requests are made in `net.rs`.

use super::{
    btn, div, ibtn, px, rgb, Context, Div, Explorer, FontWeight, InteractiveElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, BG3, BORDER, MONO, MUTED, PRIMARY, SURFACE,
    TEXT, TEXT2,
};
use crate::contributions::{Detail, Row};

#[derive(Default)]
pub struct ContribUi {
    pub rows: Vec<Row>,
    pub loading: bool,
    pub loaded: bool,
    pub err: Option<SharedString>,
    pub warning: Option<SharedString>,
    pub req: u64,
    pub sel: Option<Sel>,
}

pub struct Sel {
    pub index: usize,
    pub loading: bool,
    pub err: Option<SharedString>,
    pub detail: Option<Detail>,
    pub req: u64,
}

fn dash(v: &Option<String>) -> String {
    v.clone().unwrap_or_else(|| "—".to_string())
}

impl Explorer {
    /// Forget the contributions of the previously selected EHR (and drop answers still in flight for it).
    pub fn reset_contrib(&mut self) {
        let req = self.x.contrib.req + 1;
        self.x.contrib = ContribUi {
            req,
            ..ContribUi::default()
        };
    }

    fn load_contributions(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        let comps: Vec<(String, String)> = self
            .comps
            .iter()
            .map(|c| {
                (
                    c.uid.to_string(),
                    [&c.template, &c.name, &c.uid]
                        .iter()
                        .find(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let req = self.x.contrib.req + 1;
        self.x.contrib = ContribUi {
            req,
            loading: true,
            ..ContribUi::default()
        };
        self.analytics.track("ehr_contributions_viewed", None);
        self.spawn_net(
            cx,
            async move { server.contributions(&ehr, comps).await },
            move |this, res, _cx| {
                if this.x.contrib.req != req {
                    return;
                }
                this.x.contrib.loading = false;
                match res {
                    Ok(l) => {
                        this.x.contrib.rows = l.rows;
                        this.x.contrib.warning = l.warning.map(SharedString::from);
                        this.x.contrib.loaded = true;
                    }
                    Err(e) => this.x.contrib.err = Some(e.into()),
                }
            },
        );
    }

    fn select_contribution(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(row) = self.x.contrib.rows.get(i).cloned() else {
            return;
        };
        if self.x.contrib.sel.as_ref().is_some_and(|s| s.index == i) {
            self.x.contrib.sel = None;
            return;
        }
        let req = self.x.contrib.sel.as_ref().map_or(0, |s| s.req) + 1;
        let mut sel = Sel {
            index: i,
            loading: false,
            err: None,
            detail: None,
            req,
        };
        let (Some(uid), Some(server), Some(ehr)) = (
            row.uid.clone(),
            self.server.clone(),
            self.selected_ehr_ref().map(|e| e.id.to_string()),
        ) else {
            sel.err = Some(
                "This server did not report a contribution reference for this version.".into(),
            );
            self.x.contrib.sel = Some(sel);
            return;
        };
        sel.loading = true;
        self.x.contrib.sel = Some(sel);
        let list_req = self.x.contrib.req;
        self.spawn_net(
            cx,
            async move { server.contribution(&ehr, &uid).await },
            move |this, res, _cx| {
                if this.x.contrib.req != list_req {
                    return;
                }
                let Some(sel) = this
                    .x
                    .contrib
                    .sel
                    .as_mut()
                    .filter(|s| s.index == i && s.req == req)
                else {
                    return;
                };
                sel.loading = false;
                match res {
                    Ok(d) => sel.detail = Some(d),
                    Err(e) => sel.err = Some(format!("Failed to load contribution: {e}").into()),
                }
            },
        );
    }

    /// Open the composition a contribution's COMPOSITION version refers to, if this EHR's list has it.
    fn open_contributed_composition(&mut self, version_id: &str, cx: &mut Context<Self>) {
        let base = version_id.split("::").next().unwrap_or(version_id);
        if let Some(i) = self
            .comps
            .iter()
            .position(|c| c.uid.split("::").next() == Some(base))
        {
            self.open_composition(i, cx);
        }
    }

    pub fn contributions_card(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.x.contrib;
        let title = div()
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT))
            .child(if c.loaded {
                format!("Contributions ({})", c.rows.len())
            } else {
                "Contributions".to_string()
            });
        let note = |t: String, color: u32| div().text_size(px(12.)).text_color(rgb(color)).child(t);
        let mut card = div()
            .id("contrib-card")
            .max_h(px(430.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(6.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .min_w_0()
            .overflow_hidden();
        if self.server.is_none() {
            card = card.child(note(
                "Contributions are read from a server's revision histories — pick one in Servers."
                    .into(),
                MUTED,
            ));
        } else if c.loading {
            card = card.child(note(
                "Loading revision histories and resolving contributions…".into(),
                MUTED,
            ));
        } else if let Some(e) = &c.err {
            card = card
                .child(note(e.to_string(), 0xff7b7b))
                .child(div().flex().child(btn(
                    "contrib-retry",
                    "Retry",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.load_contributions(cx);
                        cx.notify();
                    }),
                )));
        } else if !c.loaded {
            card = card
                .child(note("openEHR has no “list contributions” call, so they are rebuilt from the revision histories of the EHR_STATUS, the DIRECTORY and every composition (one request per version).".into(), MUTED))
                .child(div().flex().child(ibtn("contrib-load", "download", "Load contributions", false, cx.listener(|this, _, _, cx| {
                    this.load_contributions(cx);
                    cx.notify();
                }))));
        } else {
            if let Some(w) = &c.warning {
                card = card.child(note(w.to_string(), 0xffd93d));
            }
            if c.rows.is_empty() {
                card = card.child(note("No contributions found.".into(), MUTED));
            }
            for (i, r) in c.rows.iter().enumerate() {
                let on = c.sel.as_ref().is_some_and(|s| s.index == i);
                card = card.child(
                    div()
                        .id(("contrib-row", i))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_2()
                        .py_1()
                        .rounded(px(4.))
                        .bg(rgb(if on { BG3 } else { SURFACE }))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_contribution(i, cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .gap_3()
                                .text_size(px(12.))
                                .child(
                                    div()
                                        .w(px(180.))
                                        .flex_none()
                                        .font_family(MONO)
                                        .text_color(rgb(TEXT))
                                        .child(dash(&r.time_committed)),
                                )
                                .child(
                                    div()
                                        .w(px(90.))
                                        .flex_none()
                                        .text_color(rgb(PRIMARY))
                                        .child(dash(&r.change_type)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(rgb(TEXT2))
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .overflow_hidden()
                                        .child(dash(&r.committer)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(format!(
                                    "{}{}",
                                    r.summary(),
                                    if r.uid.is_none() {
                                        "  ·  no contribution reference"
                                    } else {
                                        ""
                                    }
                                )),
                        ),
                );
                if let Some(sel) = c.sel.as_ref().filter(|s| s.index == i) {
                    card = card.child(self.contribution_detail(sel, cx));
                }
            }
        }
        div().flex().flex_col().gap_2().child(title).child(card)
    }

    /// The Contribution viewer: audit details and the versions committed together.
    fn contribution_detail(&self, sel: &Sel, cx: &mut Context<Self>) -> Div {
        let mut col = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .ml_2()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(PRIMARY))
            .bg(rgb(BG3));
        if sel.loading {
            return col.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child("Loading contribution…"),
            );
        }
        if let Some(e) = &sel.err {
            return col.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0xff7b7b))
                    .child(e.clone()),
            );
        }
        let Some(d) = &sel.detail else { return col };
        let kv = |k: &'static str, v: String, mono: bool| {
            let value = div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .text_color(rgb(TEXT))
                .child(v);
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .w(px(120.))
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(k),
                )
                .child(if mono { value.font_family(MONO) } else { value })
        };
        col = col.child(kv("Contribution UID", d.uid.clone(), true));
        match &d.audit {
            Some(a) => {
                for (k, v, mono) in [
                    ("Change type", &a.change_type, false),
                    ("Committer", &a.committer, false),
                    ("Time committed", &a.time_committed, true),
                    ("System ID", &a.system_id, true),
                    ("Description", &a.description, false),
                ] {
                    if let Some(v) = v {
                        col = col.child(kv(k, v.clone(), mono));
                    }
                }
            }
            None => {
                col = col.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child("No audit details returned by the server."),
                )
            }
        }
        col = col.child(
            div()
                .pt_1()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT))
                .child(format!("Versions ({})", d.versions.len())),
        );
        if d.versions.is_empty() {
            col = col.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child("This contribution has no version references."),
            );
        }
        for (i, v) in d.versions.iter().enumerate() {
            let openable = v.kind.as_deref() == Some("COMPOSITION")
                && self
                    .comps
                    .iter()
                    .any(|c| c.uid.split("::").next() == v.id.split("::").next());
            let id = v.id.clone();
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(110.))
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(rgb(PRIMARY))
                            .child(v.kind.clone().unwrap_or_else(|| "—".into())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(MONO)
                            .text_size(px(12.))
                            .text_color(rgb(TEXT))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .overflow_hidden()
                            .child(v.id.clone()),
                    )
                    .children(openable.then(|| {
                        btn(
                            ("contrib-open", i),
                            "Open",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.open_contributed_composition(&id, cx);
                                cx.notify();
                            }),
                        )
                    })),
            );
        }
        col
    }
}
