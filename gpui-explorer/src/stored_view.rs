//! AQL Runner: server-side stored queries (`AqlRunner.vue`'s "Stored Queries (server)" panel). Pure parsing is in `stored.rs`.

use super::{
    btn, div, is_inspector_shortcut, px, rgb, stored, Context, Div, ElementId, Explorer, Field,
    FontWeight, Instant, InteractiveElement, KeyDownEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, BG3, BORDER, MONO, MUTED, PRIMARY, SURFACE, TEXT,
    TEXT2,
};

/// The stored query whose definition is open below the list.
pub struct StoredSel {
    pub name: String,
    pub version: Option<String>,
    pub def: Option<stored::Definition>,
    pub err: Option<SharedString>,
    pub loading: bool,
    /// One input per `$param` of the AQL text.
    pub params: Vec<(String, Field)>,
    pub req: u64,
}

impl Explorer {
    /// Forget everything about the previous server's stored queries.
    pub fn reset_stored(&mut self) {
        self.x.stored.clear();
        self.x.stored_err = None;
        self.x.stored_loading = false;
        self.x.stored_loaded = false;
        self.x.stored_req += 1;
        self.x.stored_sel = None;
    }

    fn toggle_stored(&mut self, cx: &mut Context<Self>) {
        self.x.stored_open = !self.x.stored_open;
        if self.x.stored_open && !self.x.stored_loaded && !self.x.stored_loading {
            self.load_stored_list(cx);
        }
    }

    pub fn load_stored_list(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        self.x.stored_req += 1;
        let req = self.x.stored_req;
        self.x.stored_loading = true;
        self.x.stored_err = None;
        self.spawn_net(
            cx,
            async move { server.stored_queries().await },
            move |this, res, _cx| {
                if this.x.stored_req != req {
                    return;
                }
                this.x.stored_loading = false;
                match res {
                    Ok(list) => {
                        this.x.stored = list;
                        this.x.stored_loaded = true;
                    }
                    Err(e) => this.x.stored_err = Some(e.into()),
                }
            },
        );
    }

    fn select_stored(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.x.stored.get(i).cloned() else {
            return;
        };
        if self
            .x
            .stored_sel
            .as_ref()
            .is_some_and(|c| c.name == s.name && c.version == s.version)
        {
            self.x.stored_sel = None; // clicking the open one closes it
            return;
        }
        let Some(server) = self.server.clone() else {
            return;
        };
        self.x.stored_req += 1;
        let req = self.x.stored_req;
        self.x.stored_sel = Some(StoredSel {
            name: s.name.clone(),
            version: s.version.clone(),
            def: None,
            err: None,
            loading: true,
            params: Vec::new(),
            req,
        });
        let (name, version) = (s.name, s.version);
        let _ = window;
        self.spawn_net(
            cx,
            async move {
                server
                    .stored_query_definition(&name, version.as_deref())
                    .await
            },
            move |this, res, cx| {
                let Some(sel) = this.x.stored_sel.as_mut().filter(|c| c.req == req) else {
                    return;
                };
                sel.loading = false;
                match res {
                    Ok(def) => {
                        let names = def
                            .q
                            .as_deref()
                            .map(stored::param_names)
                            .unwrap_or_default();
                        sel.params = names
                            .into_iter()
                            .map(|n| (n, Field::new(cx, "", false, "value")))
                            .collect();
                        sel.def = Some(def);
                    }
                    Err(e) => sel.err = Some(e.into()),
                }
            },
        );
    }

    fn run_stored(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        let Some(sel) = self.x.stored_sel.as_ref().filter(|s| s.def.is_some()) else {
            return;
        };
        if self.aql_loading {
            return;
        }
        let (name, version) = (sel.name.clone(), sel.version.clone());
        let params: Vec<(String, String)> = sel
            .params
            .iter()
            .map(|(n, f)| (n.clone(), f.text.clone()))
            .collect();
        self.error = None;
        self.aql_loading = true;
        self.aql_req += 1;
        let req = self.aql_req;
        let t = Instant::now();
        self.analytics.track("aql_stored_query_executed", None);
        self.spawn_net(
            cx,
            async move {
                server
                    .execute_stored_query(&name, version.as_deref(), &params)
                    .await
            },
            move |this, res, _cx| {
                if this.aql_req != req {
                    return;
                }
                this.aql_loading = false;
                match res {
                    Ok(o) => this.show_aql_out(o, t),
                    Err(e) => this.error = Some(e.into()),
                }
            },
        );
    }

    fn stored_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
                self.run_stored(cx);
                cx.notify();
                return;
            }
            "escape" => {
                self.x.stored_sel = None;
                cx.notify();
                return;
            }
            _ => {}
        }
        let paste = Self::paste_for(ks, cx);
        let Some(sel) = self.x.stored_sel.as_mut() else {
            return;
        };
        if let Some((_, f)) = sel
            .params
            .iter_mut()
            .find(|(_, f)| f.focus.is_focused(window))
        {
            f.handle_key(ks, paste);
        }
        cx.notify();
        cx.stop_propagation();
    }

    /// The toggle that opens the stored-query list.
    pub fn stored_toggle(&self, cx: &mut Context<Self>) -> super::Stateful<Div> {
        let n = if self.x.stored_loaded {
            format!("Stored ({})", self.x.stored.len())
        } else {
            "Stored".to_string()
        };
        btn(
            "stored-toggle",
            n,
            self.x.stored_open,
            cx.listener(|this, _, _, cx| {
                this.toggle_stored(cx);
                cx.notify();
            }),
        )
    }

    /// The list of server-side stored queries and, below it, the selected definition with its parameters.
    pub fn stored_section(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        if !self.x.stored_open {
            return None;
        }
        let list = self.stored_list(cx);
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(list)
                .children(self.stored_panel(window, cx)),
        )
    }

    /// The one-line state shown above (or instead of) the list.
    fn stored_status_note(&self) -> Option<Div> {
        if self.server.is_none() {
            return Some(note(
                "Stored queries live on a server — pick one in Servers.",
                false,
            ));
        }
        if self.x.stored_loading {
            return Some(note("Loading stored queries…", false));
        }
        if let Some(e) = &self.x.stored_err {
            return Some(note(&format!("Could not load stored queries: {e}"), true));
        }
        self.x
            .stored
            .is_empty()
            .then(|| note("No stored queries on this server.", false))
    }

    fn stored_list(&mut self, cx: &mut Context<Self>) -> super::Stateful<Div> {
        let mut list = div()
            .id("stored-query-list")
            .flex()
            .flex_col()
            .max_h(px(150.))
            .overflow_y_scroll()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE));
        if let Some(n) = self.stored_status_note() {
            list = list.child(n);
        }
        let open = self
            .x
            .stored_sel
            .as_ref()
            .map(|s| (s.name.clone(), s.version.clone()));
        for (i, s) in self.x.stored.iter().enumerate() {
            let on = open
                .as_ref()
                .is_some_and(|(n, v)| *n == s.name && *v == s.version);
            let meta = [
                s.version.as_ref().map(|v| format!("v{v}")),
                s.kind.clone(),
                s.saved_time.clone(),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            list = list.child(
                div()
                    .id(("stored-row", i))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .h(px(34.))
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(if on { BG3 } else { SURFACE }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_stored(i, window, cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if on { PRIMARY } else { TEXT }))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .overflow_hidden()
                            .child(s.name.clone()),
                    )
                    .child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(meta)),
            );
        }
        list
    }

    /// The selected definition: AQL text, one input per parameter and the Execute button.
    fn stored_panel(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let sel = self.x.stored_sel.as_ref()?;
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE))
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.stored_key(ev, window, cx)),
            );
        let title = format!(
            "{}{}",
            sel.name,
            sel.version
                .as_ref()
                .map(|v| format!("  v{v}"))
                .unwrap_or_default()
        );
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(PRIMARY))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child("Read-only"),
                )
                .child(div().flex_1())
                .child(btn(
                    "stored-close",
                    "Close",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.x.stored_sel = None;
                        cx.notify();
                    }),
                )),
        );
        if sel.loading {
            panel = panel.child(note("Loading definition…", false));
        }
        if let Some(e) = &sel.err {
            panel = panel.child(note(&format!("Could not load the definition: {e}"), true));
        }
        if let Some(def) = &sel.def {
            let q = def
                .q
                .clone()
                .unwrap_or_else(|| "(the server returned no AQL text)".to_string());
            panel = panel.child(
                div()
                    .id("stored-aql")
                    .max_h(px(110.))
                    .overflow_y_scroll()
                    .p_2()
                    .rounded(px(4.))
                    .bg(rgb(BG3))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .text_color(rgb(TEXT))
                    .children(q.lines().map(|l| {
                        div().child(if l.is_empty() {
                            " ".to_string()
                        } else {
                            l.to_string()
                        })
                    })),
            );
            for (i, (name, f)) in sel.params.iter().enumerate() {
                panel = panel.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(150.))
                                .font_family(MONO)
                                .text_size(px(12.))
                                .text_color(rgb(TEXT2))
                                .child(format!("${name}")),
                        )
                        .child(div().w(px(340.)).child(Self::input_box(
                            f,
                            ElementId::from(("stored-param", i)),
                            window,
                        ))),
                );
            }
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(btn(
                        "stored-run",
                        if self.aql_loading {
                            "Running…"
                        } else {
                            "Execute"
                        },
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.run_stored(cx);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("Blank parameters are not sent · Enter executes · Esc closes"),
                    ),
            );
        }
        Some(panel)
    }
}

fn note(t: &str, err: bool) -> Div {
    div()
        .p_3()
        .text_size(px(12.))
        .text_color(rgb(if err { 0xff7b7b } else { MUTED }))
        .child(t.to_string())
}
