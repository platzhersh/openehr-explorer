//! Features ported from the Tauri app after the first PoC: saved AQL queries + result export, composition version
//! history + delete, EHR create/delete, and the template OPT XML view. Pure logic lives in `saved_queries.rs`,
//! `export.rs` and `net.rs` (all unit-tested); this file is the GPUI glue.

use super::{
    btn, div, export, fake_uuid, highlight, hscroll, ibtn, inspector_ui, is_inspector_shortcut,
    net, opt_meta, px, rgb, saved_queries, uniform_list, AqlTable, ClipboardItem, Context, Div,
    Ehr, ElementId, Explorer, Field, FluentBuilder, FontWeight, InteractiveElement, KeyDownEvent,
    Keystroke, ListHorizontalSizingBehavior, ParentElement, Range, ScrollStrategy, SharedString,
    Stateful, StatefulInteractiveElement, Styled, UniformListScrollHandle, View, Window, BG, BG2,
    BG3, BORDER, MONO, MUTED, PRIMARY, SUCCESS, SURFACE, TEXT, TEXT2,
};

/// A template lifecycle action awaiting confirmation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TplAction {
    Delete,
    Retire,
    Unretire,
}

impl TplAction {
    fn question(self) -> &'static str {
        match self {
            TplAction::Delete => "Delete this template permanently?",
            TplAction::Retire => "Retire this template?",
            TplAction::Unretire => "Unretire this template?",
        }
    }
}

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
    /// Template tag filter box (Better Platform only; `None` elsewhere).
    pub tag_filter: Option<Field>,
    /// The unfiltered template list while a tag filter is applied (`templates` then holds the matching subset).
    pub tpl_all: Option<Vec<super::Template>>,
    pub tag_active: Option<String>,
    pub tag_busy: bool,
    pub tag_err: Option<SharedString>,
    pub tag_req: u64,
    /// Tags of the selected template (name to values).
    pub tpl_tags: std::collections::BTreeMap<String, Vec<String>>,
    pub tpl_tags_err: Option<SharedString>,
    /// Template id + action the confirmation row is asking about (a different selection never inherits it).
    pub confirm_tpl: Option<(TplAction, String)>,
    pub saved: Vec<saved_queries::SavedQuery>,
    pub saved_open: bool,
    /// Reconstructed contributions of the selected EHR (see `contrib_view.rs`).
    pub contrib: crate::contrib_view::ContribUi,
    /// Server-side stored queries of the AQL Runner (see `stored_view.rs`).
    pub stored: Vec<crate::stored::Summary>,
    pub stored_err: Option<SharedString>,
    pub stored_loading: bool,
    pub stored_loaded: bool,
    pub stored_open: bool,
    pub stored_req: u64,
    pub stored_sel: Option<crate::stored_view::StoredSel>,
    pub save_name: Option<Field>,
    /// Bottom-right notice: (message, is_error).
    pub toast: Option<(SharedString, bool)>,
    pub versions: Vec<net::VersionRow>,
    pub versions_err: Option<SharedString>,
    pub versions_loading: bool,
    pub confirm_delete_comp: bool,
    pub ehr_form: Option<EhrForm>,
    pub term: Option<super::terminology_view::TermUi>,
    pub tree: super::comp_tree_view::TreeUi,
    /// Sidebar collapsed to the icon rail (remembered in `gpui-ui.json`).
    pub rail: bool,
    /// Ctrl (Cmd on macOS) is held: the sidebar shows its shortcut chips.
    pub mod_held: bool,
    pub palette: Option<super::palette_view::PaletteUi>,
    pub compose: Option<super::comp_edit_view::CompEd>,
    pub dir: super::directory_view::DirUi,
    pub dir_form: Option<super::directory_view::DirForm>,
    pub paths: super::flat_paths::PathsUi,
    pub upload: Option<super::template_upload::TplUpload>,
    pub status_form: Option<super::status_edit::StatusForm>,
    /// The EHR Filters form (shown in the detail pane, like the create form).
    pub filter_form: Option<crate::filters::FilterForm>,
    /// Search-box history (in-memory, newest first) and whether its list is open.
    pub history: Vec<String>,
    pub history_open: bool,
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
    pub comp_state: Option<net::CompositionState>,
    pub comp_state_err: Option<SharedString>,
    /// `comp_req` of the composition whose restore is in flight (a restore only counts as busy for that open composition).
    pub restoring: Option<u64>,
    /// Uid of the version the viewer actually loaded (the list row's uid can change under an open viewer).
    pub viewing_uid: Option<SharedString>,
    pub status_tab: StatusTab,
    pub status_hist: Vec<net::VersionRow>,
    pub status_hist_err: Option<SharedString>,
    pub status_hist_loading: bool,
    /// Version id currently shown instead of the latest status.
    pub status_viewing: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatusTab {
    Summary,
    Json,
    History,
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
            tag_filter: None,
            tpl_all: None,
            tag_active: None,
            tag_busy: false,
            tag_err: None,
            tag_req: 0,
            tpl_tags: Default::default(),
            tpl_tags_err: None,
            confirm_tpl: None,
            saved: saved_queries::load_from(&saved_queries::path()).unwrap_or_default(),
            saved_open: false,
            contrib: Default::default(),
            stored: Vec::new(),
            stored_err: None,
            stored_loading: false,
            stored_loaded: false,
            stored_open: false,
            stored_req: 0,
            stored_sel: None,
            save_name: None,
            toast: None,
            status: None,
            status_json: Vec::new(),
            status_err: None,
            status_loading: false,
            comp_state: None,
            comp_state_err: None,
            restoring: None,
            viewing_uid: None,
            status_tab: StatusTab::Summary,
            status_hist: Vec::new(),
            status_hist_err: None,
            status_hist_loading: false,
            status_viewing: None,
            versions: Vec::new(),
            versions_err: None,
            versions_loading: false,
            confirm_delete_comp: false,
            ehr_form: None,
            term: None,
            tree: Default::default(),
            rail: super::ui_state::load().sidebar_collapsed,
            mod_held: false,
            palette: None,
            compose: None,
            dir: Default::default(),
            dir_form: None,
            paths: super::flat_paths::PathsUi::new(),
            upload: None,
            status_form: None,
            filter_form: None,
            history: Vec::new(),
            history_open: false,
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

    pub(crate) fn paste_for(ks: &Keystroke, cx: &mut Context<Self>) -> Option<String> {
        if (ks.modifiers.control || ks.modifiers.platform) && ks.key == "v" {
            cx.read_from_clipboard().and_then(|c| c.text())
        } else {
            None
        }
    }

    /// The id of the active server profile (saved queries are scoped to it).
    pub(crate) fn server_scope(&self) -> Option<String> {
        self.active_profile
            .clone()
            .filter(|_| self.server.is_some())
    }

    // ---- saved queries + export (AqlRunner.vue) -------------------------------------------------------

    fn current_query_text(&self) -> String {
        self.aql_editor
            .as_ref()
            .map(|ae| ae.ed.text())
            .unwrap_or_else(|| self.query.to_string())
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
        let Some(name) = self.x.save_name.as_ref().map(|f| f.text.trim().to_string()) else {
            return;
        };
        if name.is_empty() {
            self.notify_err("Give the query a name first");
            return;
        }
        let q = saved_queries::new_query(
            &name,
            &self.current_query_text(),
            self.server_scope().as_deref(),
        );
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
        let Some(f) = self.x.save_name.as_mut() else {
            return;
        };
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

    pub(crate) fn load_saved_query(&mut self, id: &str) {
        let Some(q) = self.x.saved.iter().find(|q| q.id == id).cloned() else {
            return;
        };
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
                    let write =
                        net::runtime().spawn_blocking(move || std::fs::write(&path, content));
                    cx.spawn(async move |this, cx| {
                        let res = write
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|r| r.map_err(|e| e.to_string()));
                        this.update(cx, |this, cx| {
                            match res {
                                Ok(()) => this.notify_ok(format!("Saved {}", p.display())),
                                Err(e) => {
                                    this.notify_err(format!("Failed to save {}: {e}", p.display()))
                                }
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
        let n_saved =
            saved_queries::for_server(&self.x.saved, self.server_scope().as_deref()).len();
        let mut bar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(btn(
                "save-query",
                "Save query",
                false,
                cx.listener(|this, _, window, cx| {
                    this.begin_save_query(window, cx);
                    cx.notify();
                }),
            ))
            .child(btn(
                "saved-toggle",
                format!("Saved ({n_saved})"),
                self.x.saved_open,
                cx.listener(|this, _, _, cx| {
                    this.x.saved_open = !this.x.saved_open;
                    cx.notify();
                }),
            ))
            .child(self.stored_toggle(cx));
        if has_rows {
            bar = bar
                .child(div().w(px(1.)).h(px(18.)).bg(rgb(BORDER)))
                .child(btn(
                    "export-csv",
                    "Export CSV",
                    false,
                    cx.listener(|this, _, _, cx| this.export_results("csv", cx)),
                ))
                .child(btn(
                    "export-json",
                    "Export JSON",
                    false,
                    cx.listener(|this, _, _, cx| this.export_results("json", cx)),
                ))
                .child(btn(
                    "copy-tsv",
                    "Copy",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.copy_results(cx);
                        cx.notify();
                    }),
                ));
        }
        let name_bar = self.x.save_name.as_ref().map(|f| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    this.save_name_key(ev, window, cx)
                }))
                .child(div().w(px(320.)).child(Self::input_box(
                    f,
                    ElementId::from("save-name"),
                    window,
                )))
                .child(btn(
                    "save-confirm",
                    "Save",
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.commit_save_query();
                        cx.notify();
                    }),
                ))
                .child(btn(
                    "save-cancel",
                    "Cancel",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.x.save_name = None;
                        cx.notify();
                    }),
                ))
        });
        let list = self.x.saved_open.then(|| {
            let items: Vec<saved_queries::SavedQuery> =
                saved_queries::for_server(&self.x.saved, self.server_scope().as_deref())
                    .into_iter()
                    .cloned()
                    .collect();
            let mut col = div()
                .id("saved-query-list")
                .flex()
                .flex_col()
                .max_h(px(170.))
                .overflow_y_scroll()
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(SURFACE));
            if items.is_empty() {
                col = col.child(
                    div()
                        .p_3()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child("No saved queries yet — write a query and press “Save query”."),
                );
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
                        .child(
                            div()
                                .w(px(200.))
                                .flex_none()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT))
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .overflow_hidden()
                                .child(q.name.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family(MONO)
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .overflow_hidden()
                                .child(q.query.split_whitespace().collect::<Vec<_>>().join(" ")),
                        )
                        .child(btn(
                            ("saved-load", i),
                            "Load",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.load_saved_query(&load_id);
                                cx.notify();
                            }),
                        ))
                        .child(btn(
                            ("saved-del", i),
                            "Delete",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.delete_saved_query(&del_id);
                                cx.notify();
                            }),
                        )),
                );
            }
            col
        });
        let stored = self.stored_section(window, cx);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(bar)
            .children(name_bar)
            .children(list)
            .children(stored)
    }

    // ---- EHR status ---------------------------------------------------------------------------------

    pub fn reset_status(&mut self) {
        self.reset_contrib();
        self.x.status = None;
        self.x.status_json.clear();
        self.x.status_err = None;
        self.x.status_loading = false;
        self.x.status_tab = StatusTab::Summary;
        self.x.status_hist.clear();
        self.x.status_hist_err = None;
        self.x.status_hist_loading = false;
        self.x.status_viewing = None;
        self.reset_directory();
        self.x.status_form = None;
    }

    pub(crate) fn demo_status(e: &Ehr, n: u32) -> serde_json::Value {
        serde_json::json!({
            "_type": "EHR_STATUS", "archetype_node_id": "openEHR-EHR-EHR_STATUS.generic.v1",
            "name": { "_type": "DV_TEXT", "value": "EHR Status" },
            "uid": { "_type": "OBJECT_VERSION_ID", "value": format!("{}::local.demo.org::{n}", e.id) },
            "subject": { "external_ref": { "id": { "_type": "HIER_OBJECT_ID", "value": e.subject.clone().map(|s| s.to_string()).unwrap_or_default() }, "namespace": "demo", "type": "PERSON" } },
            "is_queryable": n > 1, "is_modifiable": true,
        })
    }

    pub(crate) fn set_status(&mut self, v: &serde_json::Value) {
        self.x.status = Some(net::parse_ehr_status(v));
        self.x.status_json = Self::json_lines(v);
    }

    /// Fetch the EHR_STATUS of the EHR that was just selected (stale answers are dropped via `ehr_req`).
    pub fn load_ehr_status(&mut self, cx: &mut Context<Self>) {
        self.reset_status();
        self.load_directory(cx);
        let Some(e) = self.selected_ehr_ref().cloned() else {
            return;
        };
        let Some(server) = self.server.clone() else {
            self.set_status(&Self::demo_status(&e, 2));
            return;
        };
        self.x.status_loading = true;
        let req = self.ehr_req;
        let id = e.id.to_string();
        self.spawn_net(
            cx,
            async move { server.ehr_status(&id).await },
            move |this, res, _cx| {
                if this.ehr_req != req {
                    return;
                }
                this.x.status_loading = false;
                match res {
                    Ok(Some(v)) => this.set_status(&v),
                    Ok(None) => {}
                    Err(e) => this.x.status_err = Some(e.into()),
                }
            },
        );
    }

    /// Fetch the status revision history (on first opening of the History tab).
    fn load_status_history(&mut self, cx: &mut Context<Self>) {
        self.x.status_hist.clear();
        self.x.status_hist_err = None;
        let Some(e) = self.selected_ehr_ref().cloned() else {
            return;
        };
        let Some(server) = self.server.clone() else {
            let mk = |n: u32, ct: &str, d: Option<&str>, t: &str| net::VersionRow {
                version_id: format!("{}::local.demo.org::{n}", e.id),
                preceding: (n > 1).then(|| format!("{}::local.demo.org::{}", e.id, n - 1)),
                change_type: Some(ct.into()),
                committer: Some("Dr. A. Kessler".into()),
                time_committed: Some(t.into()),
                description: d.map(String::from),
            };
            self.x.status_hist = vec![
                mk(
                    2,
                    "modification",
                    Some("Made queryable"),
                    "2026-08-21T10:00:00Z",
                ),
                mk(1, "creation", None, "2026-08-20T09:15:00Z"),
            ];
            return;
        };
        self.x.status_hist_loading = true;
        let req = self.ehr_req;
        let id = e.id.to_string();
        self.spawn_net(
            cx,
            async move { server.ehr_status_versions(&id).await },
            move |this, res, _cx| {
                if this.ehr_req != req {
                    return;
                }
                this.x.status_hist_loading = false;
                match res {
                    Ok(v) => this.x.status_hist = v,
                    Err(e) => this.x.status_hist_err = Some(e.into()),
                }
            },
        );
    }

    /// Show a historical version of the status (`None` = back to the latest one).
    fn view_status_version(&mut self, version: Option<String>, cx: &mut Context<Self>) {
        let Some(version) = version else {
            self.x.status_tab = StatusTab::Summary;
            self.load_ehr_status(cx);
            return;
        };
        let Some(e) = self.selected_ehr_ref().cloned() else {
            return;
        };
        self.x.status_viewing = Some(version.clone());
        self.x.status_tab = StatusTab::Summary;
        self.x.status_err = None;
        let Some(server) = self.server.clone() else {
            let n: u32 = version
                .rsplit("::")
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(1);
            self.set_status(&Self::demo_status(&e, n));
            return;
        };
        self.x.status_loading = true;
        let req = self.ehr_req;
        let id = e.id.to_string();
        self.spawn_net(
            cx,
            async move { server.ehr_status_at(&id, Some(&version)).await },
            move |this, res, _cx| {
                if this.ehr_req != req {
                    return;
                }
                this.x.status_loading = false;
                match res {
                    Ok(Some(v)) => this.set_status(&v),
                    Ok(None) => {
                        this.x.status = None;
                        this.x.status_json.clear();
                    }
                    Err(e) => this.x.status_err = Some(e.into()),
                }
            },
        );
    }

    fn history_row(
        &self,
        i: usize,
        latest: usize,
        v: &net::VersionRow,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = v.version_id.clone();
        let shown = self.x.status_viewing.as_deref() == Some(id.as_str())
            || (self.x.status_viewing.is_none() && i == latest);
        let cell = |w: f32, t: String| {
            div()
                .w(px(w))
                .flex_none()
                .px_2()
                .whitespace_nowrap()
                .text_ellipsis()
                .overflow_hidden()
                .child(t)
        };
        let short = v
            .version_id
            .split_once("::")
            .map_or(v.version_id.as_str(), |(_, rest)| rest);
        let label = if i == latest {
            format!("{short}  (latest)")
        } else {
            short.to_string()
        };
        let dash = |o: &Option<String>| o.clone().unwrap_or_else(|| "—".into());
        div()
            .id(("status-ver", i))
            .flex()
            .w_full()
            .overflow_hidden()
            .h(px(30.))
            .items_center()
            .rounded(px(4.))
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(rgb(TEXT))
            .bg(rgb(if shown { BG3 } else { SURFACE }))
            .hover(|s| s.bg(rgb(BG3)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view_status_version(Some(id.clone()), cx);
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .overflow_hidden()
                    .font_family(MONO)
                    .child(label),
            )
            .child(cell(100., dash(&v.change_type)))
            .child(cell(130., dash(&v.committer)))
            .child(cell(170., dash(&v.time_committed)))
    }

    fn history_body(&self, cx: &mut Context<Self>) -> Div {
        if self.x.status_hist_loading {
            return card_note("Loading…".into(), MUTED);
        }
        if let Some(e) = &self.x.status_hist_err {
            return card_note(format!("Version history unavailable: {e}"), 0xff7b7b);
        }
        if self.x.status_hist.is_empty() {
            return card_note("The server reported no versions.".into(), MUTED);
        }
        let latest = net::latest_version_index(&self.x.status_hist);
        let mut col = div().flex().flex_col().gap_1().w_full().min_w_0();
        for (i, v) in self.x.status_hist.iter().enumerate() {
            col = col.child(self.history_row(i, latest, v, cx));
        }
        col.child(card_note("Click a version to view it.".into(), MUTED))
    }

    fn status_tabs(&self, cx: &mut Context<Self>) -> Div {
        let tab = self.x.status_tab;
        div()
            .flex()
            .gap_2()
            .child(btn(
                "status-tab-summary",
                "Summary",
                tab == StatusTab::Summary,
                cx.listener(|this, _, _, cx| {
                    this.x.status_tab = StatusTab::Summary;
                    cx.notify();
                }),
            ))
            .child(btn(
                "status-tab-json",
                "JSON",
                tab == StatusTab::Json,
                cx.listener(|this, _, _, cx| {
                    this.x.status_tab = StatusTab::Json;
                    cx.notify();
                }),
            ))
            .child(btn(
                "status-tab-history",
                "History",
                tab == StatusTab::History,
                cx.listener(|this, _, _, cx| {
                    this.x.status_tab = StatusTab::History;
                    if this.x.status_hist.is_empty() && !this.x.status_hist_loading {
                        this.load_status_history(cx);
                    }
                    cx.notify();
                }),
            ))
    }

    /// Summary / JSON body of the status card once a status is loaded.
    fn status_loaded_body(&self, s: &net::EhrStatusSummary, cx: &mut Context<Self>) -> Div {
        let kv = |k: &'static str, v: String| {
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .w(px(130.))
                        .flex_none()
                        .text_size(px(13.))
                        .text_color(rgb(MUTED))
                        .child(k),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .font_family(MONO)
                        .text_color(rgb(TEXT))
                        .child(v),
                )
        };
        let flag = |b: Option<bool>| b.map_or("—".to_string(), |b| b.to_string());
        let dash = |o: &Option<String>| o.clone().unwrap_or_else(|| "—".into());
        let mut body = div().flex().flex_col().gap_1();
        if let Some(v) = &self.x.status_viewing {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .pb_1()
                    .text_size(px(12.))
                    .text_color(rgb(TEXT2))
                    .child(format!("Viewing version {v}"))
                    .child(btn(
                        "status-latest",
                        "Back to latest",
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.view_status_version(None, cx);
                            cx.notify();
                        }),
                    )),
            );
        }
        if self.x.status_tab == StatusTab::Json {
            let col = self.x.status_json.iter().fold(
                div()
                    .flex()
                    .flex_col()
                    .font_family(MONO)
                    .text_size(px(12.))
                    .text_color(rgb(TEXT)),
                |col, l| col.child(div().child(l.clone())),
            );
            return body.child(col);
        }
        let editable = self.x.status_viewing.is_none();
        body.child(kv("Status UID", dash(&s.uid)))
            .child(kv("Subject ID", dash(&s.subject_id)))
            .child(kv("Namespace", dash(&s.subject_namespace)))
            .child(kv("Queryable", flag(s.is_queryable)))
            .child(kv("Modifiable", flag(s.is_modifiable)))
            .child(kv("Archetype node", dash(&s.archetype_node_id)))
            .when(editable, |d| {
                d.child(div().pt_1().flex().child(ibtn(
                    "status-edit",
                    "pencil",
                    "Edit status",
                    false,
                    cx.listener(|this, _, window, cx| {
                        this.open_status_form(window, cx);
                        cx.notify();
                    }),
                )))
            })
    }

    pub fn ehr_status_card(&self, cx: &mut Context<Self>) -> Div {
        let title = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child("EHR Status"),
            )
            .child(self.status_tabs(cx));
        let card = div()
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
        let body = if self.x.status_tab == StatusTab::History {
            self.history_body(cx)
        } else if self.x.status_loading {
            card_note("Loading…".into(), MUTED)
        } else if let Some(e) = &self.x.status_err {
            card_note(format!("EHR status unavailable: {e}"), 0xff7b7b)
        } else if let Some(s) = &self.x.status {
            self.status_loaded_body(s, cx)
        } else {
            card_note("The server has no EHR_STATUS for this EHR.".into(), MUTED)
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(title)
            .child(card.child(body))
    }

    // ---- composition state banner + restore (Better Platform) ---------------------------------------

    /// Ask the server whether the open composition is deleted / superseded (Better Platform only; other types have no such call).
    pub fn load_comp_state(&mut self, cx: &mut Context<Self>) {
        self.x.comp_state = None;
        self.x.comp_state_err = None;
        let Some(c) = self.comp_sel.and_then(|i| self.comps.get(i)).cloned() else {
            return;
        };
        let Some(server) = self.server.clone() else {
            return;
        };
        let req = self.comp_req;
        let uid = c.uid.to_string();
        self.spawn_net(
            cx,
            async move { server.composition_state(&uid).await },
            move |this, res, _cx| {
                if this.comp_req != req {
                    return;
                }
                match res {
                    Ok(state) => this.x.comp_state = state,
                    Err(e) => this.x.comp_state_err = Some(e.into()),
                }
            },
        );
    }

    /// Keep the listed row in step with the version that was actually loaded (name, composer and start time can differ
    /// between versions, e.g. after "View latest"). Uses the same fields the list query selects.
    pub fn refresh_comp_row(&mut self, i: usize, uid: &str, v: &serde_json::Value) {
        let text = |p: &[&str]| {
            p.iter()
                .try_fold(v, |n, k| n.get(*k))
                .and_then(|n| n.as_str())
                .map(String::from)
        };
        if let Some(c) = self.comps.get_mut(i).filter(|c| c.uid.as_ref() == uid) {
            if let Some(t) = text(&["name", "value"]) {
                c.name = t.into();
            }
            if let Some(t) = text(&["composer", "name"]) {
                c.composer = t.into();
            }
            if let Some(t) = text(&["context", "start_time", "value"]) {
                c.committed = t.into();
            }
        }
    }

    /// Re-open the composition under a different version uid (after a restore, or "view latest").
    fn reopen_composition_as(&mut self, uid: String, cx: &mut Context<Self>) {
        let Some(i) = self.comp_sel else { return };
        if let Some(c) = self.comps.get_mut(i) {
            c.uid = uid.into();
        }
        self.open_composition(i, cx);
    }

    fn restore_open_composition(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.x.comp_state.clone() else {
            return;
        };
        let Some(server) = self.server.clone() else {
            return;
        };
        let req = self.comp_req;
        if self.x.restoring == Some(req) {
            return;
        }
        self.x.restoring = Some(req);
        self.x.comp_state_err = None;
        // The listed row that holds the superseded uid; matched by uid so it still resolves if the user navigated away.
        let old_uid = self
            .comp_sel
            .and_then(|i| self.comps.get(i))
            .map(|c| c.uid.clone());
        self.analytics.track("composition_restored", None);
        self.spawn_net(
            cx,
            async move { server.restore_composition(&state.latest_uid).await },
            move |this, res, cx| {
                // Only the restore that owns the flag may clear it (a newer restore for another composition keeps its own).
                if this.x.restoring == Some(req) {
                    this.x.restoring = None;
                }
                if let (Ok(new_uid), Some(old)) = (&res, &old_uid) {
                    if let Some(row) = this.comps.iter_mut().find(|c| &c.uid == old) {
                        row.uid = new_uid.clone().into();
                    }
                }
                match res {
                    Ok(new_uid) if this.comp_req == req && this.view == View::Composition => {
                        this.notify_ok("Composition restored");
                        this.reopen_composition_as(new_uid, cx);
                    }
                    Ok(_) => this.notify_ok("Composition restored"),
                    Err(e) if this.comp_req == req => this.x.comp_state_err = Some(e.into()),
                    Err(e) => this.notify_err(e),
                }
            },
        );
    }

    /// Banner above the composition tabs: "Deleted" (with Restore) or "Not latest version" (with View latest).
    pub fn composition_state_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let Some(st) = self.x.comp_state.as_ref() else {
            // The metadata lookup itself failed: say so instead of silently showing no banner.
            let e = self.x.comp_state_err.as_ref()?;
            return Some(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(6.))
                    .bg(rgb(SURFACE))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .text_size(px(13.))
                    .text_color(rgb(0xff7b7b))
                    .child(format!("Composition state unavailable: {e}")),
            );
        };
        if !st.deleted && st.is_latest {
            return None;
        }
        let badge = |t: &'static str| {
            div()
                .px_2()
                .py(px(2.))
                .rounded(px(4.))
                .bg(rgb(BG3))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(PRIMARY))
                .child(t)
        };
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .rounded(px(6.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .text_size(px(13.))
            .text_color(rgb(TEXT2));
        if st.deleted {
            row = row.child(badge("Deleted"));
        }
        if !st.is_latest {
            row = row.child(badge("Not latest version"));
        }
        row = row.child(if st.deleted {
            "This composition has been deleted. Restoring it creates a new version."
        } else {
            "A newer version of this composition exists."
        });
        row = if st.deleted {
            row.child(btn(
                "comp-restore",
                if self.x.restoring == Some(self.comp_req) {
                    "Restoring…"
                } else {
                    "Restore"
                },
                true,
                cx.listener(|this, _, _, cx| {
                    this.restore_open_composition(cx);
                    cx.notify();
                }),
            ))
        } else {
            let latest = st.latest_uid.clone();
            row.child(btn(
                "comp-latest",
                "View latest version",
                true,
                cx.listener(move |this, _, _, cx| {
                    this.reopen_composition_as(latest.clone(), cx);
                    cx.notify();
                }),
            ))
        };
        if let Some(e) = &self.x.comp_state_err {
            row = row.child(div().text_color(rgb(0xff7b7b)).child(e.clone()));
        }
        Some(row)
    }

    // ---- composition versions + delete ---------------------------------------------------------------

    /// Fetch the revision history of the open composition.
    pub fn load_versions(&mut self, cx: &mut Context<Self>) {
        self.x.versions.clear();
        self.x.versions_err = None;
        let Some(c) = self.comp_sel.and_then(|i| self.comps.get(i)).cloned() else {
            return;
        };
        let Some(server) = self.server.clone() else {
            let uid = Some(net::versioned_object_uid(&c.uid))
                .filter(|u| !u.is_empty())
                .unwrap_or("8849182c-82ad-4088-a07f-48ead4180515")
                .to_string();
            self.x.versions = vec![
                net::VersionRow {
                    version_id: format!("{uid}::hospital.example.org::2"),
                    preceding: Some(format!("{uid}::hospital.example.org::1")),
                    change_type: Some("modification".into()),
                    committer: Some(c.composer.to_string()),
                    time_committed: Some(c.committed.to_string()),
                    description: Some("Corrected systolic value".into()),
                },
                net::VersionRow {
                    version_id: format!("{uid}::hospital.example.org::1"),
                    preceding: None,
                    change_type: Some("creation".into()),
                    committer: Some(c.composer.to_string()),
                    time_committed: Some(c.committed.to_string()),
                    description: None,
                },
            ];
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        self.x.versions_loading = true;
        let req = self.comp_req;
        let uid = c.uid.to_string();
        self.spawn_net(
            cx,
            async move { server.composition_versions(&ehr, &uid).await },
            move |this, res, _cx| {
                if this.comp_req != req {
                    return;
                }
                this.x.versions_loading = false;
                match res {
                    Ok(v) => this.x.versions = v,
                    Err(e) => this.x.versions_err = Some(e.into()),
                }
            },
        );
    }

    pub fn versions_body(&self) -> Div {
        if self.x.versions_loading {
            return div().p_4().text_color(rgb(MUTED)).child("Loading…");
        }
        if let Some(e) = &self.x.versions_err {
            return div()
                .p_4()
                .text_size(px(13.))
                .text_color(rgb(0xff7b7b))
                .child(format!("Version history unavailable: {e}"));
        }
        if self.x.versions.is_empty() {
            return div()
                .p_4()
                .text_color(rgb(MUTED))
                .child("The server reported no versions.");
        }
        let cell = |w: f32, text: String, mono: bool| {
            let d = div()
                .w(px(w))
                .flex_none()
                .px_3()
                .whitespace_nowrap()
                .text_ellipsis()
                .overflow_hidden()
                .child(text);
            if mono {
                d.font_family(MONO)
            } else {
                d
            }
        };
        let head = div()
            .flex()
            .h(px(34.))
            .items_center()
            .bg(rgb(BG3))
            .border_b_1()
            .border_color(rgb(BORDER))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(PRIMARY))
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
                    .child(cell(
                        380.,
                        format!(
                            "{}{}",
                            v.version_id,
                            if latest && n > 1 { "  (latest)" } else { "" }
                        ),
                        true,
                    ))
                    .child(cell(
                        110.,
                        v.change_type.clone().unwrap_or_else(|| "—".into()),
                        false,
                    ))
                    .child(cell(
                        160.,
                        v.committer.clone().unwrap_or_else(|| "—".into()),
                        false,
                    ))
                    .child(cell(
                        190.,
                        v.time_committed.clone().unwrap_or_else(|| "—".into()),
                        false,
                    ))
                    .child(cell(200., v.description.clone().unwrap_or_default(), false)),
            );
        }
        col
    }

    fn delete_open_composition(&mut self, cx: &mut Context<Self>) {
        self.x.confirm_delete_comp = false;
        let Some(i) = self.comp_sel else { return };
        let Some(c) = self.comps.get(i).cloned() else {
            return;
        };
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
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        self.x.busy = true;
        let uid = c.uid.to_string();
        let (ehr_of_req, uid_of_req) = (ehr.clone(), uid.clone());
        let req = self.comp_req;
        self.analytics.track("composition_deleted", None);
        self.spawn_net(
            cx,
            async move { server.delete_composition(&ehr, &uid).await },
            move |this, res, _cx| {
                this.x.busy = false;
                match res {
                    Ok(msg) if this.comp_req == req => finish(this, msg),
                    Ok(msg) => {
                        // The user moved on to another composition meanwhile: leave the viewer alone, but the deletion happened, so
                        // drop the composition from the list if that EHR is still the one shown.
                        if this
                            .selected_ehr_ref()
                            .is_some_and(|e| e.id.as_ref() == ehr_of_req.as_str())
                        {
                            this.comps.retain(|c| c.uid.as_ref() != uid_of_req.as_str());
                            let n = this.comps.len() as u32;
                            if let Some(e) =
                                this.selected_ehr.and_then(|s| this.shown_mut().get_mut(s))
                            {
                                e.compositions = n;
                            }
                        }
                        this.notify_ok(msg)
                    }
                    Err(e) => this.notify_err(e),
                }
            },
        );
    }

    /// Delete button + inline confirmation for the composition header.
    pub fn composition_delete_controls(&self, cx: &mut Context<Self>) -> Div {
        // A deleted composition can only be restored, not deleted again.
        if self.x.comp_state.as_ref().is_some_and(|s| s.deleted) {
            return div();
        }
        if self.x.confirm_delete_comp {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(0xff7b7b))
                        .child("Delete this composition?"),
                )
                .child(btn(
                    "comp-del-yes",
                    if self.x.busy { "Deleting…" } else { "Delete" },
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.delete_open_composition(cx);
                        cx.notify();
                    }),
                ))
                .child(btn(
                    "comp-del-no",
                    "Cancel",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.x.confirm_delete_comp = false;
                        cx.notify();
                    }),
                ))
        } else {
            div().child(ibtn(
                "comp-del",
                "trash",
                "Delete",
                false,
                cx.listener(|this, _, _, cx| {
                    this.x.confirm_delete_comp = true;
                    cx.notify();
                }),
            ))
        }
    }

    // ---- template tags (Better Platform) -------------------------------------------------------------

    /// Called after the template list was (re)loaded: the filter box exists only where the server has tags, and a fresh list is unfiltered.
    pub fn init_tag_filter(&mut self, cx: &mut Context<Self>) {
        self.x.tpl_all = None;
        self.x.tag_active = None;
        self.x.tag_err = None;
        self.x.tag_busy = false;
        self.x.tag_req += 1;
        let supported = self
            .server
            .as_ref()
            .is_some_and(|s| s.supports_template_tags());
        match (supported, self.x.tag_filter.is_some()) {
            (true, false) => {
                self.x.tag_filter = Some(Field::new(
                    cx,
                    "",
                    false,
                    "Filter by tag, e.g. ward:icu|ward:er & wound",
                ))
            }
            (false, _) => self.x.tag_filter = None,
            _ => {}
        }
        if let Some(f) = self.x.tag_filter.as_mut() {
            f.text.clear();
            f.cursor = 0;
        }
    }

    /// Fetch the tags of the selected template (called whenever the selection changes).
    pub fn load_template_tags(&mut self, cx: &mut Context<Self>) {
        self.x.tpl_tags.clear();
        self.x.tpl_tags_err = None;
        let Some(server) = self.server.clone().filter(|s| s.supports_template_tags()) else {
            return;
        };
        let Some(id) = self
            .templates
            .get(self.selected_template)
            .map(|t| t.id.to_string())
        else {
            return;
        };
        let req = self.tmpl_req;
        self.spawn_net(
            cx,
            async move { server.template_tags(&id).await },
            move |this, res, _cx| {
                if this.tmpl_req != req {
                    return;
                }
                match res {
                    Ok(t) => this.x.tpl_tags = t,
                    Err(e) => this.x.tpl_tags_err = Some(e.into()),
                }
            },
        );
    }

    fn apply_tag_filter(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.x.tag_filter.as_ref().map(|f| f.text.clone()) else {
            return;
        };
        let tags = net::parse_tag_filter(&text);
        if tags.is_empty() {
            self.clear_tag_filter(cx);
            return;
        }
        let Some(server) = self.server.clone() else {
            return;
        };
        self.x.tag_busy = true;
        self.x.tag_err = None;
        self.x.tag_req += 1;
        let req = self.x.tag_req;
        let shown = tags.join(" & ");
        self.spawn_net(
            cx,
            async move { server.template_ids_by_tags(&tags).await },
            move |this, res, cx| {
                if this.x.tag_req != req {
                    return;
                }
                this.x.tag_busy = false;
                match res {
                    Ok(ids) => {
                        let all = this
                            .x
                            .tpl_all
                            .take()
                            .unwrap_or_else(|| this.templates.clone());
                        this.templates = all
                            .iter()
                            .filter(|t| ids.iter().any(|i| i.as_str() == t.id.as_ref()))
                            .cloned()
                            .collect();
                        this.x.tpl_all = Some(all);
                        this.x.tag_active = Some(shown);
                        this.reselect_first_template(cx);
                    }
                    Err(e) => this.x.tag_err = Some(e.into()),
                }
            },
        );
    }

    fn clear_tag_filter(&mut self, cx: &mut Context<Self>) {
        self.x.tag_req += 1;
        self.x.tag_busy = false;
        self.x.tag_err = None;
        self.x.tag_active = None;
        if let Some(f) = self.x.tag_filter.as_mut() {
            f.text.clear();
            f.cursor = 0;
        }
        if let Some(all) = self.x.tpl_all.take() {
            self.templates = all;
            self.reselect_first_template(cx);
        }
    }

    fn reselect_first_template(&mut self, cx: &mut Context<Self>) {
        self.selected_template = 0;
        if self.templates.is_empty() {
            self.tree.clear();
            self.x.tpl_tags.clear();
        } else {
            self.select_template(0, cx);
        }
    }

    // ---- template delete / retire / unretire ---------------------------------------------------------

    fn selected_template_id(&self) -> Option<String> {
        self.templates
            .get(self.selected_template)
            .map(|t| t.id.to_string())
    }

    /// Delete / Retire / Unretire buttons for the selected template, with an inline confirmation. Only what the server type supports:
    /// delete on EHRBase, FerroEHR and Better; retire/unretire on Better. Demo data supports delete (in memory) only.
    pub fn template_lifecycle_controls(&self, cx: &mut Context<Self>) -> Div {
        let (can_delete, can_retire) = match &self.server {
            Some(s) => (s.can_delete_templates(), s.can_retire_templates()),
            None => (true, false),
        };
        let Some(id) = self.selected_template_id() else {
            return div();
        };
        if let Some((action, tid)) = self.x.confirm_tpl.clone().filter(|(_, t)| *t == id) {
            let _ = tid;
            return div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(if action == TplAction::Delete {
                            0xff7b7b
                        } else {
                            TEXT
                        }))
                        .child(action.question()),
                )
                .child(btn(
                    "tpl-confirm-yes",
                    if self.x.busy { "Working…" } else { "Confirm" },
                    true,
                    cx.listener(move |this, _, _, cx| {
                        this.run_template_action(action, cx);
                        cx.notify();
                    }),
                ))
                .child(btn(
                    "tpl-confirm-no",
                    "Cancel",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.x.confirm_tpl = None;
                        cx.notify();
                    }),
                ));
        }
        let ask =
            |id: &'static str, label: &'static str, action: TplAction, cx: &mut Context<Self>| {
                btn(
                    id,
                    label,
                    false,
                    cx.listener(move |this, _, _, cx| {
                        this.x.confirm_tpl = this.selected_template_id().map(|t| (action, t));
                        cx.notify();
                    }),
                )
            };
        let mut row = div().flex().items_center().gap_2();
        if can_retire {
            row = row
                .child(ask("tpl-retire", "Retire", TplAction::Retire, cx))
                .child(ask("tpl-unretire", "Unretire", TplAction::Unretire, cx));
        }
        if can_delete {
            row = row.child(ask("tpl-delete", "Delete", TplAction::Delete, cx));
        }
        row
    }

    fn run_template_action(&mut self, action: TplAction, cx: &mut Context<Self>) {
        let Some((_, id)) = self.x.confirm_tpl.take() else {
            return;
        };
        let Some(server) = self.server.clone() else {
            // Demo data: delete from the in-memory list.
            if action == TplAction::Delete {
                self.templates.retain(|t| t.id.as_ref() != id.as_str());
                self.after_template_removed(cx);
                self.notify_ok(format!("Template {id} deleted (demo data)"));
            }
            return;
        };
        self.x.busy = true;
        self.analytics.track("template_lifecycle_changed", Some(serde_json::json!({ "action": match action { TplAction::Delete => "delete", TplAction::Retire => "retire", TplAction::Unretire => "unretire" } })));
        let s2 = server.clone();
        self.spawn_net(
            cx,
            async move {
                let msg = match action {
                    TplAction::Delete => server.delete_template(&id).await?,
                    TplAction::Retire => server.set_template_retired(&id, false).await?,
                    TplAction::Unretire => server.set_template_retired(&id, true).await?,
                };
                // After a delete the list is re-read, so it reflects what the server really has.
                let list = if action == TplAction::Delete {
                    Some(s2.list_templates().await)
                } else {
                    None
                };
                Ok::<_, String>((msg, list))
            },
            move |this, res, cx| {
                this.x.busy = false;
                match res {
                    Ok((msg, list)) => {
                        if let Some(Ok(rows)) = list {
                            this.templates = rows
                                .into_iter()
                                .map(|t| super::Template {
                                    id: t.id.into(),
                                    concept: t.concept.into(),
                                    archetype: t.archetype.into(),
                                })
                                .collect();
                            this.after_template_removed(cx);
                        }
                        this.notify_ok(msg);
                    }
                    Err(e) => this.notify_err(e),
                }
            },
        );
    }

    /// The selected template is gone: select the first remaining one (or show nothing).
    fn after_template_removed(&mut self, cx: &mut Context<Self>) {
        self.selected_template = 0;
        self.x.confirm_tpl = None;
        if self.templates.is_empty() {
            self.tree.clear();
            self.x.tpl_tags.clear();
        } else {
            self.select_template(0, cx);
        }
    }

    fn tag_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if is_inspector_shortcut(ks) {
            return;
        }
        let paste = Self::paste_for(ks, cx);
        let Some(f) = self.x.tag_filter.as_mut() else {
            return;
        };
        if !f.focus.is_focused(window) {
            return;
        }
        match ks.key.as_str() {
            "enter" => self.apply_tag_filter(cx),
            "escape" => self.clear_tag_filter(cx),
            _ => f.handle_key(ks, paste),
        }
        cx.notify();
        cx.stop_propagation();
    }

    /// The filter box above the template list (nothing where the server has no tags).
    pub fn tag_filter_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(f) = self.x.tag_filter.as_ref() else {
            return div();
        };
        let active = self.x.tag_active.is_some();
        let go = btn(
            "tag-apply",
            if self.x.tag_busy { "…" } else { "Filter" },
            true,
            cx.listener(|this, _, _, cx| {
                this.apply_tag_filter(cx);
                cx.notify();
            }),
        );
        let clear = (active || !f.text.is_empty()).then(|| {
            btn(
                "tag-clear",
                "Clear",
                false,
                cx.listener(|this, _, _, cx| {
                    this.clear_tag_filter(cx);
                    cx.notify();
                }),
            )
        });
        div()
            .px_4()
            .pb_3()
            .flex()
            .flex_col()
            .gap_2()
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.tag_key(ev, window, cx)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Self::input_box(
                        f,
                        ElementId::from("tpl-tag-filter"),
                        window,
                    )))
                    .child(go)
                    .children(clear),
            )
            .children(self.x.tag_err.clone().map(|e| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0xff7b7b))
                    .child(format!("Tag filter failed: {e}"))
            }))
            .children(self.x.tag_active.clone().map(|t| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(TEXT2))
                    .child(format!(
                        "Tags: {t} · {} of {} templates",
                        self.templates.len(),
                        self.x
                            .tpl_all
                            .as_ref()
                            .map_or(self.templates.len(), |a| a.len())
                    ))
            }))
    }

    /// `name: v1, v2` chips of the selected template.
    pub fn template_tag_chips(&self) -> Option<Div> {
        if self.x.tpl_tags.is_empty() && self.x.tpl_tags_err.is_none() {
            return None;
        }
        let mut row = div().flex().flex_wrap().gap_1();
        for (name, values) in &self.x.tpl_tags {
            let text = if values.is_empty() {
                name.clone()
            } else {
                format!("{name}: {}", values.join(", "))
            };
            row = row.child(
                div()
                    .px_2()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .rounded(px(11.))
                    .bg(rgb(BG3))
                    .text_size(px(11.))
                    .text_color(rgb(PRIMARY))
                    .child(text),
            );
        }
        if let Some(e) = &self.x.tpl_tags_err {
            row = row.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0xff7b7b))
                    .child(format!("Tags unavailable: {e}")),
            );
        }
        Some(row)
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
        self.x.ehr_form = Some(EhrForm {
            id: self.x.form_seq,
            fields,
            queryable: true,
            modifiable: true,
            busy: false,
            error: None,
        });
        self.x.confirm_delete_ehr = None;
        self.x.dir_form = None;
        self.x.status_form = None;
        self.x.filter_form = None;
    }

    fn ehr_form_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
        let Some(form) = self.x.ehr_form.as_mut() else {
            return;
        };
        if let Some(f) = form.fields.iter_mut().find(|f| f.focus.is_focused(window)) {
            f.handle_key(ks, paste);
            form.error = None;
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn submit_ehr_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.x.ehr_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let opt = |f: &Field| Some(f.text.trim().to_string()).filter(|s| !s.is_empty());
        let req = net::CreateEhr {
            subject_namespace: opt(&form.fields[0]),
            subject_id: opt(&form.fields[1]),
            ehr_id: opt(&form.fields[2]),
            is_queryable: form.queryable,
            is_modifiable: form.modifiable,
        };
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
        self.spawn_net(
            cx,
            async move { server.create_ehr(&req).await },
            move |this, res, cx| match res {
                // Only the form that sent the request is updated; a different form (opened after cancelling this one) is left alone.
                Ok(id) if this.x.ehr_form.as_ref().is_none_or(|f| f.id == form_id) => {
                    this.add_created_ehr(id, subject, cx)
                }
                Ok(id) => {
                    this.ehrs.insert(
                        0,
                        Ehr {
                            id: id.clone().into(),
                            created: saved_queries::iso_now().into(),
                            subject: subject.map(Into::into),
                            system: SharedString::default(),
                            compositions: 0,
                        },
                    );
                    this.notify_ok(format!("EHR {id} created"));
                }
                Err(e) => {
                    if let Some(f) = this.x.ehr_form.as_mut().filter(|f| f.id == form_id) {
                        f.busy = false;
                        f.error = Some(e.into());
                    }
                }
            },
        );
    }

    /// Put the new EHR at the top of the list and open it.
    fn add_created_ehr(&mut self, id: String, subject: Option<String>, cx: &mut Context<Self>) {
        self.x.ehr_form = None;
        self.clear_search();
        self.ehrs.insert(
            0,
            Ehr {
                id: id.clone().into(),
                created: saved_queries::iso_now().into(),
                subject: subject.map(Into::into),
                system: SharedString::default(),
                compositions: 0,
            },
        );
        self.ehr_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.select_ehr(0, cx);
        self.notify_ok(format!("EHR {id} created"));
    }

    fn delete_selected_ehr(&mut self, cx: &mut Context<Self>) {
        let confirmed = self.x.confirm_delete_ehr.take();
        let Some(i) = self.selected_ehr else { return };
        let Some(id) = self.shown().get(i).map(|e| e.id.to_string()) else {
            return;
        };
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
        self.spawn_net(
            cx,
            async move { server.delete_ehr(&target).await },
            move |this, res, _cx| {
                this.x.busy = false;
                match res {
                    Ok(msg) => finish(this, msg),
                    Err(e) => this.notify_err(e),
                }
            },
        );
    }

    pub fn ehr_actions_bar(&self, cx: &mut Context<Self>) -> Div {
        div().px_4().pb_3().flex().child(ibtn(
            "ehr-new",
            "plus-circle",
            "New EHR",
            true,
            cx.listener(|this, _, window, cx| {
                this.open_ehr_form(window, cx);
                cx.notify();
            }),
        ))
    }

    /// Delete button + inline confirmation for the EHR detail header.
    pub fn ehr_delete_controls(&self, cx: &mut Context<Self>) -> Div {
        let current = self.selected_ehr_ref().map(|e| e.id.to_string());
        if current.is_some() && self.x.confirm_delete_ehr == current {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(0xff7b7b))
                        .child("Delete this EHR and all its data?"),
                )
                .child(btn(
                    "ehr-del-yes",
                    if self.x.busy { "Deleting…" } else { "Delete" },
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.delete_selected_ehr(cx);
                        cx.notify();
                    }),
                ))
                .child(btn(
                    "ehr-del-no",
                    "Cancel",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.x.confirm_delete_ehr = None;
                        cx.notify();
                    }),
                ))
        } else {
            div().child(btn(
                "ehr-del",
                "Delete EHR",
                false,
                cx.listener(|this, _, _, cx| {
                    this.x.confirm_delete_ehr = this.selected_ehr_ref().map(|e| e.id.to_string());
                    cx.notify();
                }),
            ))
        }
    }

    /// A pill toggle bound to a field of `Explorer` (the settings page has its own, tied to `SettingsUi`).
    pub(crate) fn x_toggle(
        id: &'static str,
        label: &'static str,
        on: bool,
        apply: impl Fn(&mut Self, bool) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let pill = div()
            .w(px(38.))
            .h(px(20.))
            .p(px(2.))
            .flex()
            .items_center()
            .rounded_full()
            .bg(rgb(if on { PRIMARY } else { BORDER }))
            .when(on, |d| d.justify_end())
            .child(
                div()
                    .size(px(16.))
                    .rounded_full()
                    .bg(rgb(if on { BG } else { MUTED })),
            );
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
        let Some(form) = self.x.ehr_form.as_ref() else {
            return div();
        };
        let labels = ["Subject namespace", "Subject id", "Custom EHR id"];
        let mut col = div().flex_1().p_6().flex().flex_col().gap_3().on_key_down(
            cx.listener(|this, ev: &KeyDownEvent, window, cx| this.ehr_form_key(ev, window, cx)),
        );
        col = col.child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(PRIMARY))
                .child("Create EHR"),
        );
        for (i, f) in form.fields.iter().enumerate() {
            col = col.child(Self::labelled(
                labels[i],
                div().w(px(420.)).child(Self::input_box(
                    f,
                    ElementId::from(("ehr-field", i)),
                    window,
                )),
            ));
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
        let Some(t) = self.templates.get(self.selected_template).cloned() else {
            return;
        };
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
        self.spawn_net(
            cx,
            async move { server.template_opt(&id).await },
            move |this, res, _cx| {
                if this.x.opt_req != req {
                    return;
                }
                this.x.opt_loading = false;
                match res {
                    Ok(xml) => this.set_opt(&xml),
                    Err(e) => this.x.opt_err = Some(e.into()),
                }
            },
        );
    }

    /// Display lines for a highlighted body: indentation is drawn as padding so highlight byte ranges stay valid.
    fn display_lines(
        lines: Vec<String>,
        lang: highlight::Lang,
    ) -> Vec<(SharedString, f32, highlight::Runs)> {
        let indents: Vec<usize> = lines
            .iter()
            .map(|l| l.len() - l.trim_start().len())
            .collect();
        let trimmed: Vec<String> = lines.iter().map(|l| l.trim_start().to_string()).collect();
        let runs = highlight::highlight_lines(lang, &trimmed);
        trimmed
            .into_iter()
            .zip(indents)
            .zip(runs)
            .map(|((t, ind), r)| (SharedString::from(t), ind as f32 * 7.2, r))
            .collect()
    }

    fn set_opt(&mut self, xml: &str) {
        self.x.opt = Self::display_lines(highlight::format_markup(xml), highlight::Lang::Xml);
        self.x.opt_meta = opt_meta::parse(xml);
    }

    /// Metadata panel above the OPT XML (author, lifecycle, purpose; technical details behind a toggle). Nothing when the OPT has no `<description>`.
    fn opt_meta_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let m = self.x.opt_meta.as_ref()?;
        let row = |k: &str, v: String, mono: bool| {
            let val = div()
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
                        .w(px(150.))
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(k.to_string()),
                )
                .child(if mono { val.font_family(MONO) } else { val })
        };
        let mut col = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .border_b_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BG2));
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
            let note = if opt_meta::lifecycle_is_non_standard(l) {
                "  (not an openEHR lifecycle value)"
            } else {
                ""
            };
            col = col.child(row("Lifecycle", format!("{l}{note}"), false));
        }
        if let Some(p) = &m.purpose {
            col = col.child(row("Purpose", p.clone(), false));
        }
        let tech = m.technical();
        if !tech.is_empty() {
            let open = self.x.opt_tech_open;
            col = col.child(div().flex().child(btn(
                "opt-tech",
                if open {
                    "Hide technical details"
                } else {
                    "Technical details"
                },
                false,
                cx.listener(|this, _, _, cx| {
                    this.x.opt_tech_open = !this.x.opt_tech_open;
                    cx.notify();
                }),
            )));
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
        let Some(t) = self.templates.get(self.selected_template).cloned() else {
            return;
        };
        let Some(server) = self.server.clone() else {
            self.x.ex_err =
                Some("Example compositions come from the server: pick one in Servers.".into());
            return;
        };
        self.x.ex_req += 1;
        let req = self.x.ex_req;
        self.x.ex_loading = true;
        let (format, detail) = (
            net::EXAMPLE_FORMATS[self.x.ex_format],
            net::EXAMPLE_DETAIL_LEVELS[self.x.ex_detail],
        );
        let id = t.id.to_string();
        self.spawn_net(
            cx,
            async move { server.template_example(&id, format, detail).await },
            move |this, res, _cx| {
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
                                Ok(v) => (
                                    serde_json::to_string_pretty(&v)
                                        .unwrap_or(body.clone())
                                        .lines()
                                        .map(str::to_string)
                                        .collect(),
                                    highlight::Lang::Json,
                                ),
                                Err(_) => (
                                    body.lines().map(str::to_string).collect(),
                                    highlight::Lang::Json,
                                ),
                            }
                        };
                        this.x.ex = Self::display_lines(lines, lang);
                    }
                    Err(e) => this.x.ex_err = Some(e.into()),
                }
            },
        );
    }

    pub fn example_body(&self, cx: &mut Context<Self>) -> Div {
        let chips = |ids: &'static str,
                     labels: Vec<&'static str>,
                     current: usize,
                     set: fn(&mut Self, usize),
                     cx: &mut Context<Self>| {
            let mut row = div().flex().items_center().gap_1();
            for (i, l) in labels.into_iter().enumerate() {
                row = row.child(btn(
                    SharedString::from(format!("{ids}-{i}")),
                    l,
                    i == current,
                    cx.listener(move |this, _, _, cx| {
                        if i != current_of(this, ids) {
                            set(this, i);
                            this.load_example(cx);
                        }
                        cx.notify();
                    }),
                ));
            }
            row
        };
        fn current_of(this: &Explorer, ids: &str) -> usize {
            if ids == "ex-fmt" {
                this.x.ex_format
            } else {
                this.x.ex_detail
            }
        }
        let bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .p_3()
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("Format"),
                    )
                    .child(chips(
                        "ex-fmt",
                        net::EXAMPLE_FORMATS.to_vec(),
                        self.x.ex_format,
                        |t, i| t.x.ex_format = i,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("Detail"),
                    )
                    .child(chips(
                        "ex-det",
                        net::EXAMPLE_DETAIL_LEVELS.to_vec(),
                        self.x.ex_detail,
                        |t, i| t.x.ex_detail = i,
                        cx,
                    )),
            );
        let body = if self.x.ex_loading {
            div().p_4().text_color(rgb(MUTED)).child("Loading…")
        } else if let Some(e) = &self.x.ex_err {
            div()
                .p_4()
                .text_size(px(13.))
                .text_color(rgb(0xff7b7b))
                .child(format!("Example unavailable: {e}"))
        } else if self.x.ex.is_empty() {
            div()
                .p_4()
                .text_color(rgb(MUTED))
                .child("No example loaded")
        } else {
            div().flex().flex_col().flex_1().child(
                uniform_list(
                    "example-lines",
                    self.x.ex.len(),
                    cx.processor(|this, range: Range<usize>, _w, _cx| {
                        range
                            .map(|i| {
                                let (text, indent, runs) = &this.x.ex[i];
                                div()
                                    .h(px(20.))
                                    .pl(px(12. + *indent))
                                    .font_family(MONO)
                                    .text_size(px(12.))
                                    .text_color(rgb(TEXT))
                                    .whitespace_nowrap()
                                    .child(inspector_ui::highlighted(text, runs))
                            })
                            .collect()
                    }),
                )
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .with_width_from_item(hscroll::widest(
                    self.x
                        .ex
                        .iter()
                        .map(|(t, indent, _)| hscroll::width(t) + (*indent / 7.0) as usize),
                ))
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
            return div()
                .p_4()
                .text_size(px(13.))
                .text_color(rgb(0xff7b7b))
                .child(format!("OPT unavailable: {e}"));
        }
        if self.x.opt.is_empty() {
            return div().p_4().text_color(rgb(MUTED)).child("No OPT loaded");
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .children(self.opt_meta_panel(cx))
            .child(
                uniform_list(
                    "opt-lines",
                    self.x.opt.len(),
                    cx.processor(|this, range: Range<usize>, _w, _cx| {
                        range
                            .map(|i| {
                                let (text, indent, runs) = &this.x.opt[i];
                                div()
                                    .h(px(20.))
                                    .pl(px(12. + *indent))
                                    .font_family(MONO)
                                    .text_size(px(12.))
                                    .text_color(rgb(TEXT))
                                    .whitespace_nowrap()
                                    .child(inspector_ui::highlighted(text, runs))
                            })
                            .collect()
                    }),
                )
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .with_width_from_item(hscroll::widest(
                    self.x
                        .opt
                        .iter()
                        .map(|(t, indent, _)| hscroll::width(t) + (*indent / 7.0) as usize),
                ))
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
            .child(btn(
                "tpl-tab-tree",
                "Web Template",
                tab == TplTab::Tree,
                cx.listener(|this, _, _, cx| {
                    this.x.tpl_tab = TplTab::Tree;
                    cx.notify();
                }),
            ))
            .child(btn(
                "tpl-tab-opt",
                "OPT (XML)",
                tab == TplTab::Opt,
                cx.listener(|this, _, _, cx| {
                    this.x.tpl_tab = TplTab::Opt;
                    if this.x.opt.is_empty() && !this.x.opt_loading {
                        this.load_opt(cx);
                    }
                    cx.notify();
                }),
            ))
            .child(btn(
                "tpl-tab-example",
                "Example",
                tab == TplTab::Example,
                cx.listener(|this, _, _, cx| {
                    this.x.tpl_tab = TplTab::Example;
                    if this.x.ex.is_empty() && !this.x.ex_loading {
                        this.load_example(cx);
                    }
                    cx.notify();
                }),
            ))
    }
}

fn home_dir() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(Into::into)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn card_note(text: String, color: u32) -> Div {
    div()
        .text_size(px(13.))
        .whitespace_nowrap()
        .text_color(rgb(color))
        .child(text)
}
