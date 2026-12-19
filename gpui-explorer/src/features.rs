//! Features ported from the Tauri app after the first PoC: saved AQL queries + result export, composition version
//! history + delete, EHR create/delete, and the template OPT XML view. Pure logic lives in `saved_queries.rs`,
//! `export.rs` and `net.rs` (all unit-tested); this file is the GPUI glue.

use super::{
    opt_meta,
    btn, is_inspector_shortcut, net, px, rgb, saved_queries, uniform_list, export, highlight, inspector_ui, AqlTable, ClipboardItem, Context, Div, ElementId, Ehr, Explorer, Field,
    FluentBuilder, FontWeight, InteractiveElement, KeyDownEvent, Keystroke, ParentElement, Range, ScrollStrategy, SharedString, Stateful, StatefulInteractiveElement, Styled, UniformListScrollHandle, View, Window,
    div, fake_uuid, BG, BG3, BG2, BORDER, MONO, MUTED, PRIMARY, SUCCESS, SURFACE, TEXT,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TplTab {
    Tree,
    Opt,
    Example,
}

/// "New EHR" form (same inputs as `EhrCreateDialog.vue`).
pub struct EhrForm {
    /// Identifies this form instance, so a late response from an earlier (cancelled) form cannot touch a newer one.
    pub id: u64,
    /// 0 = subject namespace, 1 = subject id, 2 = custom EHR id.
    pub fields: Vec<Field>,
    pub queryable: bool,
    pub modifiable: bool,
    pub busy: bool,
    pub error: Option<SharedString>,
}

pub struct State {
    /// Index into `net::EXAMPLE_FORMATS` / `net::EXAMPLE_DETAIL_LEVELS` (defaults: FLAT, medium — what the Tauri composition form asks for).
    pub ex_format: usize,
    pub ex_detail: usize,
    pub ex: Vec<(SharedString, f32, highlight::Runs)>,
    pub ex_err: Option<SharedString>,
    pub ex_loading: bool,
    pub ex_req: u64,
    pub ex_scroll: UniformListScrollHandle,
    pub opt_meta: Option<opt_meta::OptMeta>,
    pub opt_tech_open: bool,
    pub saved: Vec<saved_queries::SavedQuery>,
    pub saved_open: bool,
    pub save_name: Option<Field>,
    /// Bottom-right notice: (message, is_error).
    pub toast: Option<(SharedString, bool)>,
    pub versions: Vec<net::VersionRow>,
    pub versions_err: Option<SharedString>,
    pub versions_loading: bool,
    pub confirm_delete_comp: bool,
    pub ehr_form: Option<EhrForm>,
    /// The EHR id the delete confirmation was opened for (a different selection never inherits it).
    pub confirm_delete_ehr: Option<String>,
    pub form_seq: u64,
    pub busy: bool,
    pub tpl_tab: TplTab,
    pub opt: Vec<(SharedString, f32, highlight::Runs)>,
    pub opt_err: Option<SharedString>,
    pub opt_loading: bool,
    pub opt_req: u64,
    pub opt_scroll: UniformListScrollHandle,
    /// EHR status of the selected EHR: `None` summary + no error + not loading = the server has none (404).
    pub status: Option<net::EhrStatusSummary>,
    pub status_json: Vec<SharedString>,
    pub status_err: Option<SharedString>,
    pub status_loading: bool,
    pub status_raw: bool,
}

impl State {
    pub fn new() -> Self {
        Self {
            ex_format: 2,
            ex_detail: 1,
            ex: Vec::new(),
            ex_err: None,
            ex_loading: false,
            ex_req: 0,
            ex_scroll: UniformListScrollHandle::new(),
            opt_meta: None,
            opt_tech_open: false,
            saved: saved_queries::load_from(&saved_queries::path()).unwrap_or_default(),
            saved_open: false,
            save_name: None,
            toast: None,
            status: None,
            status_json: Vec::new(),
            status_err: None,
            status_loading: false,
            status_raw: false,
            versions: Vec::new(),
            versions_err: None,
            versions_loading: false,
            confirm_delete_comp: false,
            ehr_form: None,
            confirm_delete_ehr: None,
            form_seq: 0,
            busy: false,
            tpl_tab: TplTab::Tree,
            opt: Vec::new(),
            opt_err: None,
            opt_loading: false,
            opt_req: 0,
            opt_scroll: UniformListScrollHandle::new(),
        }
    }
}

const DEMO_OPT: &str = r#"<?xml version="1.0" encoding="UTF-8"?><template xmlns="http://schemas.openehr.org/v1"><language><terminology_id><value>ISO_639-1</value></terminology_id><code_string>en</code_string></language><description><original_author id="name">demo</original_author></description><uid><value>1b3f2c70-8a31-4f45-9d0e-0c2f4a6a1e11</value></uid><template_id><value>Vital Signs</value></template_id><concept>Vital Signs</concept><definition><rm_type_name>COMPOSITION</rm_type_name><node_id>openEHR-EHR-COMPOSITION.encounter.v1</node_id><!-- demo data: pick a server for the real OPT --></definition></template>"#;

impl Explorer {
    // ---- helpers -------------------------------------------------------------------------------------

    pub fn notify_ok(&mut self, msg: impl Into<SharedString>) {
        self.x.toast = Some((msg.into(), false));
    }

    pub fn notify_err(&mut self, msg: impl Into<SharedString>) {
        self.x.toast = Some((msg.into(), true));
    }

    pub fn toast_view(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (msg, err) = self.x.toast.clone()?;
        Some(
            div()
                .id("toast")
                .absolute()
                .bottom_4()
                .right_4()
                .max_w(px(520.))
                .p_3()
                .rounded(px(6.))
                .bg(rgb(if err { 0x3a1f2b } else { 0x16342b }))
                .border_1()
                .border_color(rgb(if err { 0xff7b7b } else { SUCCESS }))
                .text_size(px(13.))
                .text_color(rgb(if err { 0xff7b7b } else { SUCCESS }))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.x.toast = None;
                    cx.notify();
                }))
                .child(msg),
        )
    }

    fn paste_for(ks: &Keystroke, cx: &mut Context<Self>) -> Option<String> {
        if (ks.modifiers.control || ks.modifiers.platform) && ks.key == "v" {
            cx.read_from_clipboard().and_then(|c| c.text())
        } else {
            None
        }
    }

    /// The id of the active server profile (saved queries are scoped to it).
    fn server_scope(&self) -> Option<String> {
        self.active_profile.clone().filter(|_| self.server.is_some())
    }

    // ---- saved queries + export (AqlRunner.vue) -------------------------------------------------------

    fn current_query_text(&self) -> String {
        self.aql_editor.as_ref().map(|ae| ae.ed.text()).unwrap_or_else(|| self.query.to_string())
    }

    /// Apply one change to the shared saved-queries file (re-read first, so other writers' entries survive).
    /// Returns whether it was written; on failure an error toast is shown and the in-memory list stays as it was.
    fn mutate_saved(&mut self, change: impl FnOnce(&mut Vec<saved_queries::SavedQuery>)) -> bool {
        match saved_queries::mutate(&saved_queries::path(), change) {
            Ok(all) => {
                self.x.saved = all;
                true
            }
            Err(e) => {
                self.notify_err(format!("Could not save queries: {e}"));
                false
            }
        }
    }

    fn begin_save_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = Field::new(cx, "", false, "Query name");
        f.focus.focus(window);
        self.x.save_name = Some(f);
    }

    fn commit_save_query(&mut self) {
        let Some(name) = self.x.save_name.as_ref().map(|f| f.text.trim().to_string()) else { return };
        if name.is_empty() {
            self.notify_err("Give the query a name first");
            return;
        }
        let q = saved_queries::new_query(&name, &self.current_query_text(), self.server_scope().as_deref());
        if !self.mutate_saved(|all| saved_queries::upsert(all, q)) {
            return; // keep the name box open so the user can retry
        }
        self.x.save_name = None;
        self.x.saved_open = true;
        self.notify_ok(format!("Saved “{name}”"));
    }

    fn save_name_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if is_inspector_shortcut(ks) {
            return;
        }
        let paste = Self::paste_for(ks, cx);
        let Some(f) = self.x.save_name.as_mut() else { return };
        if !f.focus.is_focused(window) {
            return;
        }
        match ks.key.as_str() {
            "enter" => self.commit_save_query(),
            "escape" => self.x.save_name = None,
            _ => f.handle_key(ks, paste),
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn load_saved_query(&mut self, id: &str) {
        let Some(q) = self.x.saved.iter().find(|q| q.id == id).cloned() else { return };
        if let Some(ae) = self.aql_editor.as_mut() {
            ae.ed.set_text(&q.query);
            ae.dismissed_at = None;
            ae.reveal_cursor();
        }
        self.query = q.query.into();
    }

    fn delete_saved_query(&mut self, id: &str) {
        self.mutate_saved(|all| saved_queries::remove(all, id));
    }

    /// Serialise the current result grid.
    fn export_text(&self, fmt: &str) -> Option<String> {
        let t = self.table.as_ref()?;
        let n = t.ncols();
        let rows = (0..t.row_count()).map(|i| &t.cells[i * n..(i + 1) * n]);
        Some(match fmt {
            "csv" => export::csv(&t.columns, rows),
            "tsv" => export::tsv(&t.columns, rows),
            _ => export::json(&t.columns, rows),
        })
    }

    pub fn copy_results(&mut self, cx: &mut Context<Self>) {
        match self.export_text("tsv") {
            Some(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                let n = self.table.as_ref().map(AqlTable::row_count).unwrap_or(0);
                self.notify_ok(format!("Copied {n} rows (tab-separated)"));
            }
            None => self.notify_err("Run a query first"),
        }
    }

    /// Native "Save as" dialog; where the platform cannot open one (no portal / headless), fall back to the home directory.
    pub fn export_results(&mut self, fmt: &'static str, cx: &mut Context<Self>) {
        let Some(content) = self.export_text(fmt) else {
            self.notify_err("Run a query first");
            return;
        };
        let dir = home_dir();
        let name = format!("aql_results.{fmt}");
        let prompt = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let chosen = match prompt.await {
                Ok(Ok(Some(p))) => Some(p),
                Ok(Ok(None)) => None, // cancelled
                _ => Some(dir.join(&name)),
            };
            this.update(cx, |_this, cx| {
                if let Some(p) = chosen {
                    let path = p.clone();
                    let write = net::runtime().spawn_blocking(move || std::fs::write(&path, content));
                    cx.spawn(async move |this, cx| {
                        let res = write.await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string()));
                        this.update(cx, |this, cx| {
                            match res {
                                Ok(()) => this.notify_ok(format!("Saved {}", p.display())),
                                Err(e) => this.notify_err(format!("Failed to save {}: {e}", p.display())),
                            }
                            cx.notify();
                        })
                        .ok();
                    })
                    .detach();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn aql_extras(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let has_rows = self.table.is_some();
        let n_saved = saved_queries::for_server(&self.x.saved, self.server_scope().as_deref()).len();
        let mut bar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(btn("save-query", "Save query", false, cx.listener(|this, _, window, cx| {
                this.begin_save_query(window, cx);
                cx.notify();
            })))
            .child(btn("saved-toggle", format!("Saved ({n_saved})"), self.x.saved_open, cx.listener(|this, _, _, cx| {
                this.x.saved_open = !this.x.saved_open;
                cx.notify();
            })));
        if has_rows {
            bar = bar
                .child(div().w(px(1.)).h(px(18.)).bg(rgb(BORDER)))
                .child(btn("export-csv", "Export CSV", false, cx.listener(|this, _, _, cx| this.export_results("csv", cx))))
                .child(btn("export-json", "Export JSON", false, cx.listener(|this, _, _, cx| this.export_results("json", cx))))
                .child(btn("copy-tsv", "Copy", false, cx.listener(|this, _, _, cx| {
                    this.copy_results(cx);
                    cx.notify();
                })));
        }
        let name_bar = self.x.save_name.as_ref().map(|f| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.save_name_key(ev, window, cx)))
                .child(div().w(px(320.)).child(Self::input_box(f, ElementId::from("save-name"), window)))
                .child(btn("save-confirm", "Save", true, cx.listener(|this, _, _, cx| {
                    this.commit_save_query();
                    cx.notify();
                })))
                .child(btn("save-cancel", "Cancel", false, cx.listener(|this, _, _, cx| {
                    this.x.save_name = None;
                    cx.notify();
                })))
        });
        let list = self.x.saved_open.then(|| {
            let items: Vec<saved_queries::SavedQuery> = saved_queries::for_server(&self.x.saved, self.server_scope().as_deref()).into_iter().cloned().collect();
            let mut col = div().id("saved-query-list").flex().flex_col().max_h(px(170.)).overflow_y_scroll().rounded(px(6.)).border_1().border_color(rgb(BORDER)).bg(rgb(SURFACE));
            if items.is_empty() {
                col = col.child(div().p_3().text_size(px(12.)).text_color(rgb(MUTED)).child("No saved queries yet — write a query and press “Save query”."));
            }
            for (i, q) in items.into_iter().enumerate() {
                let (load_id, del_id) = (q.id.clone(), q.id.clone());
                col = col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .h(px(36.))
                        .border_b_1()
                        .border_color(rgb(BORDER))
                        .child(div().w(px(200.)).flex_none().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).whitespace_nowrap().text_ellipsis().overflow_hidden().child(q.name.clone()))
                        .child(div().flex_1().min_w_0().font_family(MONO).text_size(px(11.)).text_color(rgb(MUTED)).whitespace_nowrap().text_ellipsis().overflow_hidden().child(q.query.split_whitespace().collect::<Vec<_>>().join(" ")))
                        .child(btn(("saved-load", i), "Load", false, cx.listener(move |this, _, _, cx| {
                            this.load_saved_query(&load_id);
                            cx.notify();
                        })))
                        .child(btn(("saved-del", i), "Delete", false, cx.listener(move |this, _, _, cx| {
                            this.delete_saved_query(&del_id);
                            cx.notify();
                        }))),
                );
            }
            col
        });
        div().flex().flex_col().gap_2().child(bar).children(name_bar).children(list)
    }

    // ---- EHR status ---------------------------------------------------------------------------------

    pub fn reset_status(&mut self) {
        self.x.status = None;
        self.x.status_json.clear();
        self.x.status_err = None;
        self.x.status_loading = false;
        self.x.status_raw = false;
    }

    /// Fetch the EHR_STATUS of the EHR that was just selected (stale answers are dropped via `ehr_req`).
    pub fn load_ehr_status(&mut self, cx: &mut Context<Self>) {
        self.reset_status();
        let Some(e) = self.selected_ehr_ref().cloned() else { return };
        let Some(server) = self.server.clone() else {
            let v = serde_json::json!({
                "_type": "EHR_STATUS", "archetype_node_id": "openEHR-EHR-EHR_STATUS.generic.v1",
                "name": { "_type": "DV_TEXT", "value": "EHR Status" },
                "uid": { "_type": "OBJECT_VERSION_ID", "value": format!("{}::local.demo.org::1", e.id) },
                "subject": { "external_ref": { "id": { "_type": "HIER_OBJECT_ID", "value": e.subject.clone().map(|s| s.to_string()).unwrap_or_default() }, "namespace": "demo", "type": "PERSON" } },
                "is_queryable": true, "is_modifiable": true,
            });
            self.x.status = Some(net::parse_ehr_status(&v));
            self.x.status_json = Self::json_lines(&v);
            return;
        };
        self.x.status_loading = true;
        let req = self.ehr_req;
        let id = e.id.to_string();
        self.spawn_net(cx, async move { server.ehr_status(&id).await }, move |this, res, _cx| {
            if this.ehr_req != req {
                return;
            }
            this.x.status_loading = false;
            match res {
                Ok(Some(v)) => {
                    this.x.status = Some(net::parse_ehr_status(&v));
                    this.x.status_json = Self::json_lines(&v);
                }
                Ok(None) => {}
                Err(e) => this.x.status_err = Some(e.into()),
            }
        });
    }

    pub fn ehr_status_card(&self, cx: &mut Context<Self>) -> Div {
        let title = div().flex().items_center().justify_between().child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("EHR Status"));
        let card = div().flex().flex_col().gap_2().p_3().rounded(px(6.)).bg(rgb(SURFACE)).border_1().border_color(rgb(BORDER));
        let note = |t: String, c: u32| card_note(t, c);
        if self.x.status_loading {
            return div().flex().flex_col().gap_2().child(title).child(card.child(note("Loading…".into(), MUTED)));
        }
        if let Some(e) = &self.x.status_err {
            return div().flex().flex_col().gap_2().child(title).child(card.child(note(format!("EHR status unavailable: {e}"), 0xff7b7b)));
        }
        let Some(s) = &self.x.status else {
            return div().flex().flex_col().gap_2().child(title).child(card.child(note("The server has no EHR_STATUS for this EHR.".into(), MUTED)));
        };
        let kv = |k: &'static str, v: String| {
            div().flex().gap_3().child(div().w(px(130.)).flex_none().text_size(px(13.)).text_color(rgb(MUTED)).child(k)).child(div().text_size(px(13.)).font_family(MONO).text_color(rgb(TEXT)).child(v))
        };
        let flag = |b: Option<bool>| b.map_or("—".to_string(), |b| b.to_string());
        let raw = self.x.status_raw;
        let toggle = btn("status-raw", if raw { "Summary" } else { "JSON" }, false, cx.listener(|this, _, _, cx| {
            this.x.status_raw = !this.x.status_raw;
            cx.notify();
        }));
        let body = if raw {
            let mut col = div().flex().flex_col().font_family(MONO).text_size(px(12.)).text_color(rgb(TEXT));
            for l in &self.x.status_json {
                col = col.child(div().child(l.clone()));
            }
            col
        } else {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(kv("Status UID", s.uid.clone().unwrap_or_else(|| "—".into())))
                .child(kv("Subject ID", s.subject_id.clone().unwrap_or_else(|| "—".into())))
                .child(kv("Namespace", s.subject_namespace.clone().unwrap_or_else(|| "—".into())))
                .child(kv("Queryable", flag(s.is_queryable)))
                .child(kv("Modifiable", flag(s.is_modifiable)))
                .child(kv("Archetype node", s.archetype_node_id.clone().unwrap_or_else(|| "—".into())))
        };
        div().flex().flex_col().gap_2().child(title.child(toggle)).child(card.child(body))
    }

    // ---- composition versions + delete ---------------------------------------------------------------

    /// Fetch the revision history of the open composition.
    pub fn load_versions(&mut self, cx: &mut Context<Self>) {
        self.x.versions.clear();
        self.x.versions_err = None;
        let Some(c) = self.comp_sel.and_then(|i| self.comps.get(i)).cloned() else { return };
        let Some(server) = self.server.clone() else {
            let uid = Some(net::versioned_object_uid(&c.uid)).filter(|u| !u.is_empty()).unwrap_or("8849182c-82ad-4088-a07f-48ead4180515").to_string();
            self.x.versions = vec![
                net::VersionRow { version_id: format!("{uid}::hospital.example.org::2"), preceding: Some(format!("{uid}::hospital.example.org::1")), change_type: Some("modification".into()), committer: Some(c.composer.to_string()), time_committed: Some(c.committed.to_string()), description: Some("Corrected systolic value".into()) },
                net::VersionRow { version_id: format!("{uid}::hospital.example.org::1"), preceding: None, change_type: Some("creation".into()), committer: Some(c.composer.to_string()), time_committed: Some(c.committed.to_string()), description: None },
            ];
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else { return };
        self.x.versions_loading = true;
        let req = self.comp_req;
        let uid = c.uid.to_string();
        self.spawn_net(cx, async move { server.composition_versions(&ehr, &uid).await }, move |this, res, _cx| {
            if this.comp_req != req {
                return;
            }
            this.x.versions_loading = false;
            match res {
                Ok(v) => this.x.versions = v,
                Err(e) => this.x.versions_err = Some(e.into()),
            }
        });
    }

    pub fn versions_body(&self) -> Div {
        if self.x.versions_loading {
            return div().p_4().text_color(rgb(MUTED)).child("Loading…");
        }
        if let Some(e) = &self.x.versions_err {
            return div().p_4().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(format!("Version history unavailable: {e}"));
        }
        if self.x.versions.is_empty() {
            return div().p_4().text_color(rgb(MUTED)).child("The server reported no versions.");
        }
        let cell = |w: f32, text: String, mono: bool| {
            let d = div().w(px(w)).flex_none().px_3().whitespace_nowrap().text_ellipsis().overflow_hidden().child(text);
            if mono { d.font_family(MONO) } else { d }
        };
        let head = div().flex().h(px(34.)).items_center().bg(rgb(BG3)).border_b_1().border_color(rgb(BORDER)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(PRIMARY))
            .child(cell(380., "Version".into(), false))
            .child(cell(110., "Change".into(), false))
            .child(cell(160., "Committer".into(), false))
            .child(cell(190., "Committed".into(), false))
            .child(cell(200., "Description".into(), false));
        let mut col = div().flex().flex_col().child(head);
        let n = self.x.versions.len();
        let latest_ix = net::latest_version_index(&self.x.versions);
        for (i, v) in self.x.versions.iter().enumerate() {
            let latest = i == latest_ix;
            col = col.child(
                div()
                    .flex()
                    .h(px(34.))
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .text_size(px(12.))
                    .text_color(rgb(TEXT))
                    .bg(rgb(if i % 2 == 0 { SURFACE } else { BG2 }))
                    .child(cell(380., format!("{}{}", v.version_id, if latest && n > 1 { "  (latest)" } else { "" }), true))
                    .child(cell(110., v.change_type.clone().unwrap_or_else(|| "—".into()), false))
                    .child(cell(160., v.committer.clone().unwrap_or_else(|| "—".into()), false))
                    .child(cell(190., v.time_committed.clone().unwrap_or_else(|| "—".into()), false))
                    .child(cell(200., v.description.clone().unwrap_or_default(), false)),
            );
        }
        col
    }

    fn delete_open_composition(&mut self, cx: &mut Context<Self>) {
        self.x.confirm_delete_comp = false;
        let Some(i) = self.comp_sel else { return };
        let Some(c) = self.comps.get(i).cloned() else { return };
        let finish = move |this: &mut Self, msg: String| {
            this.comps.remove(i);
            let n = this.comps.len() as u32;
            if let Some(e) = this.selected_ehr.and_then(|s| this.shown_mut().get_mut(s)) {
                e.compositions = n;
            }
            this.reset_composition();
            this.view = View::Ehrs;
            this.notify_ok(msg);
        };
        let Some(server) = self.server.clone() else {
            finish(self, format!("Composition {} deleted (demo data)", c.name));
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else { return };
        self.x.busy = true;
        let uid = c.uid.to_string();
        let (ehr_of_req, uid_of_req) = (ehr.clone(), uid.clone());
        let req = self.comp_req;
        self.analytics.track("composition_deleted", None);
        self.spawn_net(cx, async move { server.delete_composition(&ehr, &uid).await }, move |this, res, _cx| {
            this.x.busy = false;
            match res {
                Ok(msg) if this.comp_req == req => finish(this, msg),
                Ok(msg) => {
                    // The user moved on to another composition meanwhile: leave the viewer alone, but the deletion happened, so
                    // drop the composition from the list if that EHR is still the one shown.
                    if this.selected_ehr_ref().is_some_and(|e| e.id.as_ref() == ehr_of_req.as_str()) {
                        this.comps.retain(|c| c.uid.as_ref() != uid_of_req.as_str());
                        let n = this.comps.len() as u32;
                        if let Some(e) = this.selected_ehr.and_then(|s| this.shown_mut().get_mut(s)) {
                            e.compositions = n;
                        }
                    }
                    this.notify_ok(msg)
                }
                Err(e) => this.notify_err(e),
            }
        });
    }

    /// Delete button + inline confirmation for the composition header.
    pub fn composition_delete_controls(&self, cx: &mut Context<Self>) -> Div {
        if self.x.confirm_delete_comp {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_size(px(12.)).text_color(rgb(0xff7b7b)).child("Delete this composition?"))
                .child(btn("comp-del-yes", if self.x.busy { "Deleting…" } else { "Delete" }, true, cx.listener(|this, _, _, cx| {
                    this.delete_open_composition(cx);
                    cx.notify();
                })))
                .child(btn("comp-del-no", "Cancel", false, cx.listener(|this, _, _, cx| {
                    this.x.confirm_delete_comp = false;
                    cx.notify();
                })))
        } else {
            div().child(btn("comp-del", "Delete", false, cx.listener(|this, _, _, cx| {
                this.x.confirm_delete_comp = true;
                cx.notify();
            })))
        }
    }

    // ---- EHR create / delete -------------------------------------------------------------------------

    pub fn open_ehr_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fields = vec![
            Field::new(cx, "", false, "e.g. hospital-mrn (optional)"),
            Field::new(cx, "", false, "e.g. P-10234 (optional)"),
            Field::new(cx, "", false, "UUID (optional, server generates one)"),
        ];
        fields[0].focus.focus(window);
        self.x.form_seq += 1;
        self.x.ehr_form = Some(EhrForm { id: self.x.form_seq, fields, queryable: true, modifiable: true, busy: false, error: None });
        self.x.confirm_delete_ehr = None;
    }

    fn ehr_form_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if is_inspector_shortcut(ks) {
            return;
        }
        match ks.key.as_str() {
            "tab" => {
                if ks.modifiers.shift { window.focus_prev() } else { window.focus_next() }
                cx.notify();
                return;
            }
            "enter" => {
                self.submit_ehr_form(cx);
                cx.notify();
                return;
            }
            "escape" => {
                self.x.ehr_form = None;
                cx.notify();
                return;
            }
            _ => {}
        }
        let paste = Self::paste_for(ks, cx);
        let Some(form) = self.x.ehr_form.as_mut() else { return };
        if let Some(f) = form.fields.iter_mut().find(|f| f.focus.is_focused(window)) {
            f.handle_key(ks, paste);
            form.error = None;
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn submit_ehr_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.x.ehr_form.as_mut() else { return };
        if form.busy {
            return;
        }
        let opt = |f: &Field| Some(f.text.trim().to_string()).filter(|s| !s.is_empty());
        let req = net::CreateEhr { subject_namespace: opt(&form.fields[0]), subject_id: opt(&form.fields[1]), ehr_id: opt(&form.fields[2]), is_queryable: form.queryable, is_modifiable: form.modifiable };
        if req.subject_id.is_some() != req.subject_namespace.is_some() {
            form.error = Some("A subject needs both a namespace and an id (or neither).".into());
            return;
        }
        let subject = req.subject_id.clone();
        let form_id = form.id;
        let Some(server) = self.server.clone() else {
            let mut seed = (self.ehrs.len() as u64 + 1) * 7919;
            let id = req.ehr_id.clone().unwrap_or_else(|| fake_uuid(&mut seed));
            self.add_created_ehr(id, subject, cx);
            return;
        };
        form.busy = true;
        form.error = None;
        self.analytics.track("ehr_created", None);
        self.spawn_net(cx, async move { server.create_ehr(&req).await }, move |this, res, cx| match res {
            // Only the form that sent the request is updated; a different form (opened after cancelling this one) is left alone.
            Ok(id) if this.x.ehr_form.as_ref().is_none_or(|f| f.id == form_id) => this.add_created_ehr(id, subject, cx),
            Ok(id) => {
                this.ehrs.insert(0, Ehr { id: id.clone().into(), created: saved_queries::iso_now().into(), subject: subject.map(Into::into), system: SharedString::default(), compositions: 0 });
                this.notify_ok(format!("EHR {id} created"));
            }
            Err(e) => {
                if let Some(f) = this.x.ehr_form.as_mut().filter(|f| f.id == form_id) {
                    f.busy = false;
                    f.error = Some(e.into());
                }
            }
        });
    }

    /// Put the new EHR at the top of the list and open it.
    fn add_created_ehr(&mut self, id: String, subject: Option<String>, cx: &mut Context<Self>) {
        self.x.ehr_form = None;
        self.clear_search();
        self.ehrs.insert(0, Ehr { id: id.clone().into(), created: saved_queries::iso_now().into(), subject: subject.map(Into::into), system: SharedString::default(), compositions: 0 });
        self.ehr_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.select_ehr(0, cx);
        self.notify_ok(format!("EHR {id} created"));
    }

    fn delete_selected_ehr(&mut self, cx: &mut Context<Self>) {
        let confirmed = self.x.confirm_delete_ehr.take();
        let Some(i) = self.selected_ehr else { return };
        let Some(id) = self.shown().get(i).map(|e| e.id.to_string()) else { return };
        if confirmed.as_deref() != Some(id.as_str()) {
            return; // the confirmation was for another EHR
        }
        let target = id.clone();
        let finish = move |this: &mut Self, msg: String| {
            this.ehrs.retain(|e| e.id.as_ref() != id.as_str());
            if let Some(s) = this.search.as_mut() {
                s.results.retain(|e| e.id.as_ref() != id.as_str());
            }
            this.reset_selection();
            this.notify_ok(msg);
        };
        let Some(server) = self.server.clone() else {
            finish(self, format!("EHR {target} deleted (demo data)"));
            return;
        };
        self.x.busy = true;
        self.analytics.track("ehr_deleted", None);
        self.spawn_net(cx, async move { server.delete_ehr(&target).await }, move |this, res, _cx| {
            this.x.busy = false;
            match res {
                Ok(msg) => finish(this, msg),
                Err(e) => this.notify_err(e),
            }
        });
    }

    pub fn ehr_actions_bar(&self, cx: &mut Context<Self>) -> Div {
        div().px_4().pb_3().flex().child(btn("ehr-new", "+ New EHR", true, cx.listener(|this, _, window, cx| {
            this.open_ehr_form(window, cx);
            cx.notify();
        })))
    }

    /// Delete button + inline confirmation for the EHR detail header.
    pub fn ehr_delete_controls(&self, cx: &mut Context<Self>) -> Div {
        let current = self.selected_ehr_ref().map(|e| e.id.to_string());
        if current.is_some() && self.x.confirm_delete_ehr == current {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_size(px(12.)).text_color(rgb(0xff7b7b)).child("Delete this EHR and all its data?"))
                .child(btn("ehr-del-yes", if self.x.busy { "Deleting…" } else { "Delete" }, true, cx.listener(|this, _, _, cx| {
                    this.delete_selected_ehr(cx);
                    cx.notify();
                })))
                .child(btn("ehr-del-no", "Cancel", false, cx.listener(|this, _, _, cx| {
                    this.x.confirm_delete_ehr = None;
                    cx.notify();
                })))
        } else {
            div().child(btn("ehr-del", "Delete EHR", false, cx.listener(|this, _, _, cx| {
                this.x.confirm_delete_ehr = this.selected_ehr_ref().map(|e| e.id.to_string());
                cx.notify();
            })))
        }
    }

    /// A pill toggle bound to a field of `Explorer` (the settings page has its own, tied to `SettingsUi`).
    fn x_toggle(id: &'static str, label: &'static str, on: bool, apply: impl Fn(&mut Self, bool) + 'static, cx: &mut Context<Self>) -> Stateful<Div> {
        let pill = div().w(px(38.)).h(px(20.)).p(px(2.)).flex().items_center().rounded_full().bg(rgb(if on { PRIMARY } else { BORDER })).when(on, |d| d.justify_end()).child(div().size(px(16.)).rounded_full().bg(rgb(if on { BG } else { MUTED })));
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                apply(this, !on);
                cx.notify();
            }))
            .child(pill)
            .child(div().text_size(px(13.)).text_color(rgb(TEXT)).child(label))
    }

    pub fn ehr_form_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(form) = self.x.ehr_form.as_ref() else { return div() };
        let labels = ["Subject namespace", "Subject id", "Custom EHR id"];
        let mut col = div().flex_1().p_6().flex().flex_col().gap_3().on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.ehr_form_key(ev, window, cx)));
        col = col.child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(PRIMARY)).child("Create EHR"));
        for (i, f) in form.fields.iter().enumerate() {
            col = col.child(Self::labelled(labels[i], div().w(px(420.)).child(Self::input_box(f, ElementId::from(("ehr-field", i)), window))));
        }
        let (q, m) = (form.queryable, form.modifiable);
        col = col
            .child(Self::x_toggle("ehr-queryable", "Queryable", q, |this, v| {
                if let Some(f) = this.x.ehr_form.as_mut() {
                    f.queryable = v;
                }
            }, cx))
            .child(Self::x_toggle("ehr-modifiable", "Modifiable", m, |this, v| {
                if let Some(f) = this.x.ehr_form.as_mut() {
                    f.modifiable = v;
                }
            }, cx))
            .children(form.error.clone().map(|e| div().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(e)))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(btn("ehr-create", if form.busy { "Creating…" } else { "Create" }, true, cx.listener(|this, _, _, cx| {
                        this.submit_ehr_form(cx);
                        cx.notify();
                    })))
                    .child(btn("ehr-create-cancel", "Cancel", false, cx.listener(|this, _, _, cx| {
                        this.x.ehr_form = None;
                        cx.notify();
                    }))),
            )
            .child(Self::help("Tab moves between fields · Enter creates · Esc cancels. A subject needs both namespace and id."));
        col
    }

    // ---- template OPT --------------------------------------------------------------------------------

    /// Called when the selected template changes: drop the OPT of the previous one and refetch if it is on screen.
    pub fn template_changed(&mut self, cx: &mut Context<Self>) {
        self.x.opt.clear();
        self.x.opt_err = None;
        self.x.opt_loading = false;
        self.x.opt_req += 1;
        self.x.opt_meta = None;
        self.x.ex.clear();
        self.x.ex_err = None;
        self.x.ex_loading = false;
        self.x.ex_req += 1;
        if self.x.tpl_tab == TplTab::Opt {
            self.load_opt(cx);
        }
        if self.x.tpl_tab == TplTab::Example {
            self.load_example(cx);
        }
    }

    pub fn load_opt(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.templates.get(self.selected_template).cloned() else { return };
        self.x.opt.clear();
        self.x.opt_err = None;
        let Some(server) = self.server.clone() else {
            self.set_opt(DEMO_OPT);
            return;
        };
        self.x.opt_req += 1;
        let req = self.x.opt_req;
        self.x.opt_loading = true;
        let id = t.id.to_string();
        self.spawn_net(cx, async move { server.template_opt(&id).await }, move |this, res, _cx| {
            if this.x.opt_req != req {
                return;
            }
            this.x.opt_loading = false;
            match res {
                Ok(xml) => this.set_opt(&xml),
                Err(e) => this.x.opt_err = Some(e.into()),
            }
        });
    }

    /// Display lines for a highlighted body: indentation is drawn as padding so highlight byte ranges stay valid.
    fn display_lines(lines: Vec<String>, lang: highlight::Lang) -> Vec<(SharedString, f32, highlight::Runs)> {
        let indents: Vec<usize> = lines.iter().map(|l| l.len() - l.trim_start().len()).collect();
        let trimmed: Vec<String> = lines.iter().map(|l| l.trim_start().to_string()).collect();
        let runs = highlight::highlight_lines(lang, &trimmed);
        trimmed.into_iter().zip(indents).zip(runs).map(|((t, ind), r)| (SharedString::from(t), ind as f32 * 7.2, r)).collect()
    }

    fn set_opt(&mut self, xml: &str) {
        self.x.opt = Self::display_lines(highlight::format_markup(xml), highlight::Lang::Xml);
        self.x.opt_meta = opt_meta::parse(xml);
    }

    /// Metadata panel above the OPT XML (author, lifecycle, purpose; technical details behind a toggle). Nothing when the OPT has no `<description>`.
    fn opt_meta_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let m = self.x.opt_meta.as_ref()?;
        let row = |k: &str, v: String, mono: bool| {
            let val = div().flex_1().min_w_0().text_size(px(12.)).text_color(rgb(TEXT)).child(v);
            div().flex().gap_3().child(div().w(px(150.)).flex_none().text_size(px(12.)).text_color(rgb(MUTED)).child(k.to_string())).child(if mono { val.font_family(MONO) } else { val })
        };
        let mut col = div().flex().flex_col().gap_1().p_3().border_b_1().border_color(rgb(BORDER)).bg(rgb(BG2));
        if let Some(t) = self.templates.get(self.selected_template) {
            col = col.child(row("Template ID", t.id.to_string(), true));
        }
        if let Some(a) = m.author() {
            col = col.child(row("Author", a, false));
        }
        if let Some(d) = &m.date {
            col = col.child(row("Authored", d.clone(), false));
        }
        if let Some(e) = &m.email {
            col = col.child(row("Email", e.clone(), false));
        }
        if !m.contributors.is_empty() {
            col = col.child(row("Contributors", m.contributors.join(", "), false));
        }
        if let Some(l) = &m.lifecycle {
            let note = if opt_meta::lifecycle_is_non_standard(l) { "  (not an openEHR lifecycle value)" } else { "" };
            col = col.child(row("Lifecycle", format!("{l}{note}"), false));
        }
        if let Some(p) = &m.purpose {
            col = col.child(row("Purpose", p.clone(), false));
        }
        let tech = m.technical();
        if !tech.is_empty() {
            let open = self.x.opt_tech_open;
            col = col.child(div().flex().child(btn("opt-tech", if open { "Hide technical details" } else { "Technical details" }, false, cx.listener(|this, _, _, cx| {
                this.x.opt_tech_open = !this.x.opt_tech_open;
                cx.notify();
            }))));
            if open {
                for (k, v) in tech {
                    col = col.child(row(&k, v, true));
                }
            }
        }
        Some(col)
    }

    // ---- example composition -------------------------------------------------------------------------

    pub fn load_example(&mut self, cx: &mut Context<Self>) {
        self.x.ex.clear();
        self.x.ex_err = None;
        let Some(t) = self.templates.get(self.selected_template).cloned() else { return };
        let Some(server) = self.server.clone() else {
            self.x.ex_err = Some("Example compositions come from the server: pick one in Servers.".into());
            return;
        };
        self.x.ex_req += 1;
        let req = self.x.ex_req;
        self.x.ex_loading = true;
        let (format, detail) = (net::EXAMPLE_FORMATS[self.x.ex_format], net::EXAMPLE_DETAIL_LEVELS[self.x.ex_detail]);
        let id = t.id.to_string();
        self.spawn_net(cx, async move { server.template_example(&id, format, detail).await }, move |this, res, _cx| {
            if this.x.ex_req != req {
                return;
            }
            this.x.ex_loading = false;
            match res {
                Ok(body) => {
                    let (lines, lang) = if format == "XML" {
                        (highlight::format_markup(&body), highlight::Lang::Xml)
                    } else {
                        match serde_json::from_str::<serde_json::Value>(&body) {
                            Ok(v) => (serde_json::to_string_pretty(&v).unwrap_or(body.clone()).lines().map(str::to_string).collect(), highlight::Lang::Json),
                            Err(_) => (body.lines().map(str::to_string).collect(), highlight::Lang::Json),
                        }
                    };
                    this.x.ex = Self::display_lines(lines, lang);
                }
                Err(e) => this.x.ex_err = Some(e.into()),
            }
        });
    }

    pub fn example_body(&self, cx: &mut Context<Self>) -> Div {
        let chips = |ids: &'static str, labels: Vec<&'static str>, current: usize, set: fn(&mut Self, usize), cx: &mut Context<Self>| {
            let mut row = div().flex().items_center().gap_1();
            for (i, l) in labels.into_iter().enumerate() {
                row = row.child(btn(SharedString::from(format!("{ids}-{i}")), l, i == current, cx.listener(move |this, _, _, cx| {
                    if i != current_of(this, ids) {
                        set(this, i);
                        this.load_example(cx);
                    }
                    cx.notify();
                })));
            }
            row
        };
        fn current_of(this: &Explorer, ids: &str) -> usize {
            if ids == "ex-fmt" { this.x.ex_format } else { this.x.ex_detail }
        }
        let bar = div().flex().flex_wrap().items_center().gap_4().p_3().border_b_1().border_color(rgb(BORDER))
            .child(div().flex().items_center().gap_2().child(div().text_size(px(12.)).text_color(rgb(MUTED)).child("Format")).child(chips("ex-fmt", net::EXAMPLE_FORMATS.to_vec(), self.x.ex_format, |t, i| t.x.ex_format = i, cx)))
            .child(div().flex().items_center().gap_2().child(div().text_size(px(12.)).text_color(rgb(MUTED)).child("Detail")).child(chips("ex-det", net::EXAMPLE_DETAIL_LEVELS.to_vec(), self.x.ex_detail, |t, i| t.x.ex_detail = i, cx)));
        let body = if self.x.ex_loading {
            div().p_4().text_color(rgb(MUTED)).child("Loading…")
        } else if let Some(e) = &self.x.ex_err {
            div().p_4().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(format!("Example unavailable: {e}"))
        } else if self.x.ex.is_empty() {
            div().p_4().text_color(rgb(MUTED)).child("No example loaded")
        } else {
            div().flex().flex_col().flex_1().child(
                uniform_list(
                    "example-lines",
                    self.x.ex.len(),
                    cx.processor(|this, range: Range<usize>, _w, _cx| {
                        range
                            .map(|i| {
                                let (text, indent, runs) = &this.x.ex[i];
                                div().h(px(20.)).pl(px(12. + *indent)).font_family(MONO).text_size(px(12.)).text_color(rgb(TEXT)).whitespace_nowrap().child(inspector_ui::highlighted(text, runs))
                            })
                            .collect()
                    }),
                )
                .track_scroll(self.x.ex_scroll.clone())
                .w_full()
                .flex_1(),
            )
        };
        div().flex().flex_col().flex_1().child(bar).child(body)
    }

    pub fn opt_body(&self, cx: &mut Context<Self>) -> Div {
        if self.x.opt_loading {
            return div().p_4().text_color(rgb(MUTED)).child("Loading…");
        }
        if let Some(e) = &self.x.opt_err {
            return div().p_4().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(format!("OPT unavailable: {e}"));
        }
        if self.x.opt.is_empty() {
            return div().p_4().text_color(rgb(MUTED)).child("No OPT loaded");
        }
        div().flex().flex_col().flex_1().children(self.opt_meta_panel(cx)).child(
            uniform_list(
                "opt-lines",
                self.x.opt.len(),
                cx.processor(|this, range: Range<usize>, _w, _cx| {
                    range
                        .map(|i| {
                            let (text, indent, runs) = &this.x.opt[i];
                            div().h(px(20.)).pl(px(12. + *indent)).font_family(MONO).text_size(px(12.)).text_color(rgb(TEXT)).whitespace_nowrap().child(inspector_ui::highlighted(text, runs))
                        })
                        .collect()
                }),
            )
            .track_scroll(self.x.opt_scroll.clone())
            .w_full()
            .flex_1(),
        )
    }

    pub fn template_tabs(&self, cx: &mut Context<Self>) -> Div {
        let tab = self.x.tpl_tab;
        div()
            .flex()
            .gap_2()
            .child(btn("tpl-tab-tree", "Web Template", tab == TplTab::Tree, cx.listener(|this, _, _, cx| {
                this.x.tpl_tab = TplTab::Tree;
                cx.notify();
            })))
            .child(btn("tpl-tab-opt", "OPT (XML)", tab == TplTab::Opt, cx.listener(|this, _, _, cx| {
                this.x.tpl_tab = TplTab::Opt;
                if this.x.opt.is_empty() && !this.x.opt_loading {
                    this.load_opt(cx);
                }
                cx.notify();
            })))
            .child(btn("tpl-tab-example", "Example", tab == TplTab::Example, cx.listener(|this, _, _, cx| {
                this.x.tpl_tab = TplTab::Example;
                if this.x.ex.is_empty() && !this.x.ex_loading {
                    this.load_example(cx);
                }
                cx.notify();
            })))
    }
}

fn home_dir() -> std::path::PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(Into::into).unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn card_note(text: String, color: u32) -> Div {
    div().text_size(px(13.)).text_color(rgb(color)).child(text)
}
