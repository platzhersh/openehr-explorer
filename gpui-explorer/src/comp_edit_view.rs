//! Create / edit a composition as a FLAT document (the scoped GPUI answer to the Tauri medblocks-ui form, which has no GPUI
//! counterpart). *Create* picks a template, loads the server's example FLAT composition into a plain-text editor and POSTs it; *Edit*
//! loads the open composition's FLAT form and PUTs it back with the shown version as `If-Match`. Request rules and parsing are in
//! `comp_edit.rs`.

use super::{
    btn, div, editor, highlight, inspector_ui, point, px, rgb, App, AqlEd, ClipboardItem, Context,
    Div, Explorer, FocusHandle, InteractiveElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, View, Window, BG3, BORDER, MONO, MUTED, PRIMARY, SURFACE,
    SURFACE_HOVER, TEXT,
};
use crate::comp_edit;

#[derive(Clone, PartialEq)]
pub enum Mode {
    Create,
    /// The full version uid being edited.
    Edit(String),
}

/// A minimal multi-line text area over `editor::Editor` (no syntax colouring, no completion).
pub struct FlatEd {
    ed: editor::Editor,
    focus: FocusHandle,
    scroll: ScrollHandle,
    dragging: bool,
}

pub struct CompEd {
    pub mode: Mode,
    pub ehr_id: String,
    pub template_id: String,
    ed: FlatEd,
    pub loading: bool,
    pub busy: bool,
    pub err: Option<SharedString>,
    req: u64,
}

/// Scroll `scroll` so text line `line` (20px lines, 8px padding) is visible.
pub(crate) fn reveal_line(scroll: &ScrollHandle, line: usize) {
    const LINE_H: f32 = 20.0;
    const PAD: f32 = 8.0;
    let top = PAD + line as f32 * LINE_H;
    let view_h = f32::from(scroll.bounds().size.height);
    if view_h <= 0.0 {
        return;
    }
    let off = -f32::from(scroll.offset().y);
    let new = if top < off {
        top - PAD
    } else if top + LINE_H + PAD > off + view_h {
        top + LINE_H + PAD - view_h
    } else {
        return;
    };
    scroll.set_offset(point(px(0.), px(-new.max(0.0))));
}

impl FlatEd {
    const LINE_H: f32 = 20.0;
    const PAD: f32 = 8.0;
    const FONT: f32 = AqlEd::FONT;

    fn new(cx: &mut App) -> Self {
        Self {
            ed: editor::Editor::new(""),
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            dragging: false,
        }
    }

    fn line_text(&self, line: usize) -> String {
        let s = self.ed.pos_at(line, 0);
        self.ed.chars[s..self.ed.line_end(s)].iter().collect()
    }

    fn pos_from_point(&self, p: gpui::Point<gpui::Pixels>, window: &Window) -> usize {
        let b = self.scroll.bounds();
        let off = self.scroll.offset();
        let x = f32::from(p.x - b.origin.x) - Self::PAD;
        let y = f32::from(p.y - b.origin.y) - f32::from(off.y) - Self::PAD;
        let line = ((y / Self::LINE_H).floor().max(0.0) as usize).min(self.ed.line_count() - 1);
        self.ed
            .pos_at(line, AqlEd::col_at(window, &self.line_text(line), x))
    }

    fn reveal_cursor(&mut self) {
        let (line, _) = self.ed.line_col(self.ed.cursor);
        reveal_line(&self.scroll, line);
    }

    fn row(&self, window: &Window, i: usize, line: &str, row_start: usize, focused: bool) -> Div {
        let (sel_a, sel_b) = self.ed.selection();
        let (cur_line, cur_col) = self.ed.line_col(self.ed.cursor);
        let row_end = row_start + line.chars().count();
        let mut row = div().relative().h(px(Self::LINE_H)).whitespace_nowrap();
        if sel_a < sel_b && sel_a <= row_end && sel_b > row_start {
            let x0 = AqlEd::x_of(window, line, sel_a.max(row_start) - row_start);
            let x1 = AqlEd::x_of(window, line, sel_b.min(row_end) - row_start);
            let extra = if sel_b > row_end {
                Self::FONT * 0.4
            } else {
                0.0
            };
            row = row.child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(x0))
                    .w(px(x1 - x0 + extra))
                    .h(px(Self::LINE_H))
                    .bg(rgb(0x2b4a7d)),
            );
        }
        if i == cur_line && focused {
            row = row.child(
                div()
                    .absolute()
                    .top(px(1.))
                    .left(px(AqlEd::x_of(window, line, cur_col) - 0.75))
                    .w(px(1.5))
                    .h(px(Self::LINE_H - 2.))
                    .bg(rgb(PRIMARY)),
            );
        }
        if !line.is_empty() {
            row = row.child(inspector_ui::highlighted(line, &highlight::json_line(line)));
        }
        row
    }
}

impl CompEd {
    fn new(cx: &mut App, mode: Mode, ehr_id: String, template_id: String) -> Self {
        Self {
            mode,
            ehr_id,
            template_id,
            ed: FlatEd::new(cx),
            loading: false,
            busy: false,
            err: None,
            req: 0,
        }
    }
}

impl Explorer {
    /// "New composition" from the EHR detail.
    pub fn open_compose_create(&mut self, cx: &mut Context<Self>) {
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        self.x.compose = Some(CompEd::new(cx, Mode::Create, ehr, String::new()));
        self.view = View::Compose;
    }

    /// "Edit" on the open composition: its FLAT form is fetched fresh, so what is edited is what the server holds.
    pub fn open_compose_edit(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.comp_sel.and_then(|i| self.comps.get(i)).cloned() else {
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        let uid = self
            .x
            .viewing_uid
            .as_ref()
            .filter(|u| !u.is_empty())
            .unwrap_or(&c.uid)
            .to_string();
        self.x.compose = Some(CompEd::new(
            cx,
            Mode::Edit(uid.clone()),
            ehr.clone(),
            c.template.to_string(),
        ));
        self.view = View::Compose;
        let Some(server) = self.server.clone() else {
            if let Some(ce) = self.x.compose.as_mut() {
                ce.err = Some("Editing needs a server (demo data is read-only).".into());
            }
            return;
        };
        let req = self.compose_begin_load();
        self.spawn_net(
            cx,
            async move { server.composition_flat(&ehr, &uid).await },
            move |this, res, _cx| {
                this.compose_loaded(req, res.map(|v| comp_edit::pretty(&v)));
            },
        );
    }

    fn compose_begin_load(&mut self) -> u64 {
        let Some(ce) = self.x.compose.as_mut() else {
            return 0;
        };
        ce.req += 1;
        ce.loading = true;
        ce.err = None;
        ce.req
    }

    fn compose_loaded(&mut self, req: u64, res: Result<String, String>) {
        let Some(ce) = self.x.compose.as_mut().filter(|c| c.req == req) else {
            return;
        };
        ce.loading = false;
        match res {
            Ok(text) => {
                ce.ed.ed.set_text(&text);
                ce.ed.scroll.set_offset(point(px(0.), px(0.)));
            }
            Err(e) => ce.err = Some(e.into()),
        }
    }

    /// Pick a template for a new composition and load its example FLAT document.
    pub(crate) fn compose_pick_template(&mut self, template_id: String, cx: &mut Context<Self>) {
        let Some(ce) = self.x.compose.as_mut() else {
            return;
        };
        ce.template_id = template_id.clone();
        let Some(server) = self.server.clone() else {
            ce.err = Some("Creating needs a server (demo data is read-only).".into());
            return;
        };
        let req = self.compose_begin_load();
        self.spawn_net(
            cx,
            async move {
                server
                    .template_example(&template_id, "FLAT", "medium")
                    .await
            },
            move |this, res, _cx| {
                let res = res
                    .and_then(|body| comp_edit::parse_flat(&body).map(|v| comp_edit::pretty(&v)));
                this.compose_loaded(req, res);
            },
        );
    }

    /// Validate the editor and mark it busy; `None` when there is nothing to send (the reason is shown under the editor).
    fn compose_prepare(&mut self) -> Option<(Mode, String, String, serde_json::Value)> {
        let ce = self.x.compose.as_mut()?;
        if ce.busy || ce.loading {
            return None;
        }
        let checked = if ce.template_id.is_empty() {
            Err("Pick a template first.".to_string())
        } else {
            comp_edit::parse_flat(&ce.ed.ed.text())
        };
        match checked {
            Err(e) => {
                ce.err = Some(e.into());
                None
            }
            Ok(flat) => {
                ce.busy = true;
                ce.err = None;
                Some((
                    ce.mode.clone(),
                    ce.ehr_id.clone(),
                    ce.template_id.clone(),
                    flat,
                ))
            }
        }
    }

    fn compose_submit(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        let Some((mode, ehr, tpl, flat)) = self.compose_prepare() else {
            return;
        };
        let (event, done) = match &mode {
            Mode::Create => ("composition_created", "Composition created"),
            Mode::Edit(_) => ("composition_updated", "Composition updated"),
        };
        self.analytics.track(event, None);
        self.spawn_net(
            cx,
            async move {
                match mode {
                    Mode::Create => server.create_composition(&ehr, &tpl, &flat).await,
                    Mode::Edit(uid) => server.update_composition(&ehr, &uid, &tpl, &flat).await,
                }
            },
            move |this, res, cx| this.compose_done(res, done, cx),
        );
    }

    fn compose_done(&mut self, res: Result<String, String>, done: &str, cx: &mut Context<Self>) {
        let Some(ce) = self.x.compose.as_mut() else {
            return;
        };
        ce.busy = false;
        match res {
            Err(e) => ce.err = Some(e.into()),
            Ok(uid) => {
                self.x.compose = None;
                self.reset_composition();
                self.view = View::Ehrs;
                if let Some(i) = self.selected_ehr {
                    self.select_ehr(i, cx);
                }
                self.notify_ok(format!("{done}: {uid}"));
            }
        }
    }

    fn compose_close(&mut self) {
        self.x.compose = None;
        self.view = if self.comp_sel.is_some() && self.x.viewing_uid.is_some() {
            View::Composition
        } else {
            View::Ehrs
        };
    }

    fn compose_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let m = &ks.modifiers;
        let ctrl = m.control || m.platform;
        if ks.key == "enter" && ctrl {
            self.compose_submit(cx);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        let paste = if ctrl && ks.key == "v" {
            cx.read_from_clipboard().and_then(|c| c.text())
        } else {
            None
        };
        let Some(ce) = self.x.compose.as_mut() else {
            return;
        };
        if !ce.ed.focus.is_focused(window) {
            return;
        }
        let key = editor::Key {
            name: ks.key.as_str(),
            ch: ks.key_char.as_deref(),
            ctrl,
            shift: m.shift,
            alt: m.alt,
        };
        let out = ce.ed.ed.key(&key, paste);
        if out.handled {
            ce.ed.reveal_cursor();
            if let Some(text) = out.clipboard {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            cx.notify();
            cx.stop_propagation();
        }
    }

    fn compose_mouse(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ce) = self.x.compose.as_mut() else {
            return;
        };
        let fe = &mut ce.ed;
        fe.focus.focus(window);
        let pos = fe.pos_from_point(ev.position, window);
        match ev.click_count {
            2 => fe.ed.select_word_at(pos),
            n if n >= 3 => fe.ed.select_line_at(pos),
            _ => fe.ed.click(pos, ev.modifiers.shift),
        }
        fe.dragging = ev.click_count == 1;
        fe.reveal_cursor();
        cx.notify();
    }

    fn compose_drag(&mut self, ev: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fe) = self.x.compose.as_mut().map(|c| &mut c.ed) else {
            return;
        };
        if !fe.dragging || ev.pressed_button != Some(MouseButton::Left) {
            fe.dragging = false;
            return;
        }
        let pos = fe.pos_from_point(ev.position, window);
        fe.ed.click(pos, true);
        fe.reveal_cursor();
        cx.notify();
    }

    pub fn compose_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let templates: Vec<(String, String)> = self
            .templates
            .iter()
            .map(|t| (t.id.to_string(), t.concept.to_string()))
            .collect();
        let Some(ce) = self.x.compose.as_ref() else {
            return div().flex_1().p_6().child(Self::back_to_ehrs(cx));
        };
        let creating = ce.mode == Mode::Create;
        let (title, subtitle) = if creating {
            (
                "New composition",
                format!(
                    "EHR {} · {}",
                    ce.ehr_id,
                    if ce.template_id.is_empty() {
                        "no template yet".to_string()
                    } else {
                        ce.template_id.clone()
                    }
                ),
            )
        } else {
            (
                "Edit composition",
                format!("EHR {} · {}", ce.ehr_id, ce.template_id),
            )
        };
        let mut page = div()
            .flex_1()
            .min_w_0()
            .p_6()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .child(Self::page_title(title, subtitle))
                    .child(btn(
                        "compose-close",
                        "Cancel",
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.compose_close();
                            cx.notify();
                        }),
                    )),
            );
        if creating {
            let mut list = div()
                .id("compose-templates")
                .flex()
                .flex_col()
                .max_h(px(150.))
                .overflow_y_scroll()
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(SURFACE));
            if templates.is_empty() {
                list = list.child(
                    div()
                        .p_3()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child("No templates on this server."),
                );
            }
            for (i, (id, concept)) in templates.into_iter().enumerate() {
                let on = id == ce.template_id;
                let pick = id.clone();
                list = list.child(
                    div()
                        .id(("compose-tpl", i))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .h(px(30.))
                        .cursor_pointer()
                        .bg(rgb(if on { BG3 } else { SURFACE }))
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.compose_pick_template(pick.clone(), cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(260.))
                                .text_size(px(13.))
                                .text_color(rgb(if on { PRIMARY } else { TEXT }))
                                .child(concept),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_family(MONO)
                                .text_color(rgb(MUTED))
                                .child(id),
                        ),
                );
            }
            page = page.child(Self::help("Pick a template: its example FLAT composition (medium detail) is loaded below. Edit the values, then Create.")).child(list);
        }
        let fe = &ce.ed;
        let focused = fe.focus.is_focused(window);
        let text = fe.ed.text();
        let mut starts = vec![0usize];
        starts.extend(
            fe.ed
                .chars
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == '\n')
                .map(|(i, _)| i + 1),
        );
        let mut body = div().relative().flex_1().min_w_0().p(px(FlatEd::PAD));
        for (i, line) in text.split('\n').enumerate() {
            body = body.child(fe.row(window, i, line, starts[i], focused));
        }
        let handle = fe.focus.clone();
        let scroll = fe.scroll.clone();
        let editor = div()
            .id("compose-editor")
            .track_focus(&handle)
            .track_scroll(&scroll)
            .flex_1()
            .min_h(px(160.))
            .w_full()
            .flex()
            .rounded(px(6.))
            .bg(rgb(0x11182e))
            .border_1()
            .border_color(rgb(if focused { PRIMARY } else { BORDER }))
            .font_family(MONO)
            .text_size(px(FlatEd::FONT))
            .text_color(rgb(TEXT))
            .overflow_y_scroll()
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.compose_mouse(ev, window, cx)
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                this.compose_drag(ev, window, cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, _| {
                    if let Some(ce) = this.x.compose.as_mut() {
                        ce.ed.dragging = false;
                    }
                }),
            )
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.compose_key(ev, window, cx)),
            )
            .child(body);
        let verb = if creating { "Create" } else { "Save changes" };
        let label = if ce.busy { "Saving…" } else { verb };
        page = page.child(editor).child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(btn(
                    "compose-submit",
                    label,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.compose_submit(cx);
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(if ce.loading {
                            "Loading…".to_string()
                        } else {
                            format!(
                                "Ctrl+Enter {}s · the FLAT document is sent as typed",
                                verb.to_lowercase().split(' ').next().unwrap_or("save")
                            )
                        }),
                ),
        );
        if let Some(e) = &ce.err {
            page = page.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0xff7b7b))
                    .child(e.clone()),
            );
        }
        div().flex().size_full().child(page)
    }
}
