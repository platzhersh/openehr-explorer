//! The EHR's DIRECTORY in the EHR detail: a collapsible folder tree (click a composition item to open it), and create / edit /
//! delete (the Tauri Directory tab). Edits go through a form of nested folders and items in the detail pane; saving sends the whole
//! tree (`POST` to create, `PUT` with `If-Match` to replace, `DELETE ?version_uid=`), so a concurrent change is rejected rather than
//! overwritten. The model and wire conversion are in `directory.rs`.

use super::{
    btn, div, ibtn, is_inspector_shortcut, px, rgb, Context, Div, ElementId, Explorer, Field,
    FluentBuilder, FontWeight, InteractiveElement, KeyDownEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, BORDER, MONO, MUTED, PRIMARY, SURFACE,
    SURFACE_HOVER, TEXT, TEXT2,
};
use crate::directory::{self, Folder, Item, Kind};
use std::collections::HashSet;

#[derive(Default)]
pub struct DirUi {
    pub loading: bool,
    pub loaded: bool,
    pub err: Option<SharedString>,
    pub folder: Option<Folder>,
    pub uid: Option<String>,
    pub collapsed: HashSet<Vec<usize>>,
    pub confirm_delete: bool,
    pub busy: bool,
}

pub struct EdItem {
    /// 0 = type, 1 = namespace, 2 = id.
    pub fields: Vec<Field>,
    pub scheme: String,
}

pub struct EdFolder {
    pub name: Field,
    pub items: Vec<EdItem>,
    pub folders: Vec<EdFolder>,
}

pub struct DirForm {
    pub id: u64,
    pub creating: bool,
    pub root: EdFolder,
    pub busy: bool,
    pub error: Option<SharedString>,
}

impl EdFolder {
    fn from_folder(f: &Folder, cx: &mut Context<Explorer>) -> Self {
        Self {
            name: Field::new(cx, &f.name, false, "Folder name"),
            items: f.items.iter().map(|i| EdItem::from_item(i, cx)).collect(),
            folders: f.folders.iter().map(|s| Self::from_folder(s, cx)).collect(),
        }
    }

    fn to_folder(&self) -> Folder {
        Folder {
            name: self.name.text.clone(),
            items: self
                .items
                .iter()
                .map(|i| Item {
                    ty: i.fields[0].text.clone(),
                    namespace: i.fields[1].text.clone(),
                    id: i.fields[2].text.clone(),
                    scheme: i.scheme.clone(),
                })
                .collect(),
            folders: self.folders.iter().map(Self::to_folder).collect(),
        }
    }

    fn at(&mut self, path: &[usize]) -> Option<&mut EdFolder> {
        path.iter().try_fold(self, |f, i| f.folders.get_mut(*i))
    }

    fn each_field<'a>(&'a mut self, out: &mut Vec<&'a mut Field>) {
        out.push(&mut self.name);
        for i in &mut self.items {
            out.extend(i.fields.iter_mut());
        }
        for f in &mut self.folders {
            f.each_field(out);
        }
    }
}

impl EdItem {
    fn from_item(i: &Item, cx: &mut Context<Explorer>) -> Self {
        Self {
            fields: vec![
                Field::new(cx, &i.ty, false, "Type"),
                Field::new(cx, &i.namespace, false, "Namespace"),
                Field::new(cx, &i.id, false, "Composition uid / object id"),
            ],
            scheme: i.scheme.clone(),
        }
    }
}

impl Explorer {
    pub fn reset_directory(&mut self) {
        self.x.dir = DirUi::default();
        self.x.dir_form = None;
    }

    pub fn load_directory(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        self.x.dir.loading = true;
        let req = self.ehr_req;
        self.spawn_net(
            cx,
            async move { server.directory(&ehr).await },
            move |this, res, _cx| {
                if this.ehr_req != req {
                    return;
                }
                this.x.dir.loading = false;
                this.x.dir.loaded = true;
                match res {
                    Ok(v) => this.set_directory(v.as_ref()),
                    Err(e) => this.x.dir.err = Some(e.into()),
                }
            },
        );
    }

    fn set_directory(&mut self, v: Option<&serde_json::Value>) {
        self.x.dir.err = None;
        self.x.dir.uid = v.and_then(directory::version_uid).map(String::from);
        self.x.dir.folder = v.map(directory::parse);
        self.x.dir.collapsed.clear();
    }

    fn open_composition_ref(&mut self, id: &str, cx: &mut Context<Self>) {
        match self
            .comps
            .iter()
            .position(|c| directory::matches_composition(&c.uid, id))
        {
            Some(i) => self.open_composition(i, cx),
            None => self.notify_err(format!(
                "Composition {} is not in this EHR's loaded list",
                directory::short_id(id)
            )),
        }
    }

    // ---- form ----------------------------------------------------------------------------------------

    pub fn open_directory_form(
        &mut self,
        creating: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seed = match (&self.x.dir.folder, creating) {
            (Some(f), false) => f.clone(),
            _ => Folder {
                name: "Patient Record".into(),
                items: vec![],
                folders: vec![],
            },
        };
        let root = EdFolder::from_folder(&seed, cx);
        root.name.focus.focus(window);
        self.x.form_seq += 1;
        self.x.ehr_form = None;
        self.x.dir_form = Some(DirForm {
            id: self.x.form_seq,
            creating,
            root,
            busy: false,
            error: None,
        });
    }

    fn dir_form_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
            "escape" => {
                self.x.dir_form = None;
                cx.notify();
                return;
            }
            "enter" => {
                self.save_directory(cx);
                cx.notify();
                return;
            }
            _ => {}
        }
        let paste = Self::paste_for(ks, cx);
        let Some(form) = self.x.dir_form.as_mut() else {
            return;
        };
        let mut fields = Vec::new();
        form.root.each_field(&mut fields);
        if let Some(f) = fields.into_iter().find(|f| f.focus.is_focused(window)) {
            f.handle_key(ks, paste);
            form.error = None;
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn save_directory(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            if let Some(f) = self.x.dir_form.as_mut() {
                f.error = Some("Connect to a server to save a directory.".into());
            }
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        let Some(form) = self.x.dir_form.as_mut().filter(|f| !f.busy) else {
            return;
        };
        form.busy = true;
        form.error = None;
        let (body, creating, form_id) = (
            directory::to_wire(&form.root.to_folder(), true),
            form.creating,
            form.id,
        );
        let preceding = self.x.dir.uid.clone();
        let ehr_req = self.ehr_req;
        self.spawn_net(
            cx,
            async move {
                if creating {
                    server.create_directory(&ehr, &body).await
                } else {
                    server
                        .update_directory(
                            &ehr,
                            &body,
                            preceding
                                .as_deref()
                                .ok_or("The directory version is unknown; reload the EHR")?,
                        )
                        .await
                }
            },
            move |this, res, _cx| match res {
                Ok(v) => {
                    if this.x.dir_form.as_ref().is_some_and(|f| f.id == form_id) {
                        this.x.dir_form = None;
                    }
                    if this.ehr_req == ehr_req {
                        this.set_directory(Some(&v));
                    }
                    this.notify_ok(if creating {
                        "Directory created"
                    } else {
                        "Directory updated"
                    });
                }
                Err(e) => {
                    if let Some(f) = this.x.dir_form.as_mut().filter(|f| f.id == form_id) {
                        f.busy = false;
                        f.error = Some(e.into());
                    }
                }
            },
        );
    }

    fn delete_directory(&mut self, cx: &mut Context<Self>) {
        self.x.dir.confirm_delete = false;
        let (Some(server), Some(uid)) = (self.server.clone(), self.x.dir.uid.clone()) else {
            return;
        };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else {
            return;
        };
        self.x.dir.busy = true;
        let ehr_req = self.ehr_req;
        self.spawn_net(
            cx,
            async move { server.delete_directory(&ehr, &uid).await },
            move |this, res, _cx| {
                this.x.dir.busy = false;
                match res {
                    Ok(_) => {
                        if this.ehr_req == ehr_req {
                            this.set_directory(None);
                        }
                        this.notify_ok("Directory deleted");
                    }
                    Err(e) => this.notify_err(e),
                }
            },
        );
    }

    // ---- views ---------------------------------------------------------------------------------------

    /// The Directory card of the EHR detail.
    pub fn directory_card(&self, cx: &mut Context<Self>) -> Div {
        let d = &self.x.dir;
        let title = div()
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT))
            .child("Directory");
        let card = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded(px(6.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .min_w_0()
            .overflow_hidden();
        let note = |t: String, c: u32| div().text_size(px(13.)).text_color(rgb(c)).child(t);
        let body = if self.server.is_none() {
            card.child(note(
                "The directory needs a server (no demo data).".into(),
                MUTED,
            ))
        } else if d.loading || !d.loaded {
            card.child(note("Loading…".into(), MUTED))
        } else if let Some(e) = &d.err {
            card.child(note(format!("Directory unavailable: {e}"), 0xff7b7b))
        } else if let Some(folder) = &d.folder {
            let mut card = card;
            for (i, row) in directory::rows(folder, &d.collapsed)
                .into_iter()
                .enumerate()
            {
                card = card.child(self.directory_row(i, row, cx));
            }
            card.child(self.directory_controls(cx))
        } else {
            card.child(note("This EHR has no directory.".into(), MUTED))
                .child(div().pt_1().flex().child(btn(
                    "dir-create",
                    "Create directory",
                    true,
                    cx.listener(|this, _, window, cx| {
                        this.open_directory_form(true, window, cx);
                        cx.notify();
                    }),
                )))
        };
        div().flex().flex_col().gap_2().child(title).child(body)
    }

    fn directory_row(
        &self,
        i: usize,
        row: directory::Row,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let pad = px(row.depth as f32 * 20.);
        let base = div()
            .id(("dir-row", i))
            .flex()
            .items_center()
            .gap_2()
            .h(px(26.))
            .pl(pad)
            .rounded(px(4.));
        match row.kind {
            Kind::Folder {
                name,
                children,
                open,
            } => {
                let path = row.path.clone();
                base.cursor_pointer()
                    .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.x.dir.collapsed.remove(&path) {
                            this.x.dir.collapsed.insert(path.clone());
                        }
                        cx.notify();
                    }))
                    .child(toggle_mark(open))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .child(children.to_string()),
                    )
            }
            Kind::Item { item } => {
                let id = item.id.clone();
                let clickable = item.is_composition();
                base.when(clickable, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.open_composition_ref(&id, cx)),
                        )
                })
                .child(div().w(px(14.)))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(PRIMARY))
                        .child(item.ty.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .font_family(MONO)
                        .text_color(rgb(if clickable { TEXT } else { TEXT2 }))
                        .child(directory::short_id(&item.id)),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child(item.namespace.clone()),
                )
            }
        }
    }

    fn directory_controls(&self, cx: &mut Context<Self>) -> Div {
        let row = div().pt_2().flex().items_center().gap_2();
        if self.x.dir.confirm_delete {
            return row
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(0xff7b7b))
                        .child("Delete this directory?"),
                )
                .child(btn(
                    "dir-del-yes",
                    if self.x.dir.busy {
                        "Deleting…"
                    } else {
                        "Confirm"
                    },
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.delete_directory(cx);
                        cx.notify();
                    }),
                ))
                .child(btn(
                    "dir-del-no",
                    "Cancel",
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.x.dir.confirm_delete = false;
                        cx.notify();
                    }),
                ));
        }
        row.child(ibtn(
            "dir-edit",
            "pencil",
            "Edit directory",
            false,
            cx.listener(|this, _, window, cx| {
                this.open_directory_form(false, window, cx);
                cx.notify();
            }),
        ))
        .child(btn(
            "dir-delete",
            "Delete directory",
            false,
            cx.listener(|this, _, _, cx| {
                this.x.dir.confirm_delete = true;
                cx.notify();
            }),
        ))
    }

    /// The edit/create form (replaces the EHR detail while open).
    pub fn directory_form_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(form) = self.x.dir_form.as_ref() else {
            return div();
        };
        let mut n = 0usize;
        let mut rows = div().flex().flex_col().gap_2();
        Self::ed_rows(&form.root, &mut Vec::new(), &mut n, window, cx, &mut rows);
        div().flex_1().p_6().flex().flex_col().gap_3().overflow_hidden()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.dir_form_key(ev, window, cx)))
            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(PRIMARY)).child(if form.creating { "Create directory" } else { "Edit directory" }))
            .child(div().id("dir-form-scroll").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().child(rows))
            .children(form.error.clone().map(|e| div().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(e)))
            .child(div().flex().gap_2()
                .child(btn("dir-save", if form.busy { "Saving…" } else { "Save" }, true, cx.listener(|this, _, _, cx| {
                    this.save_directory(cx);
                    cx.notify();
                })))
                .child(btn("dir-cancel", "Cancel", false, cx.listener(|this, _, _, cx| {
                    this.x.dir_form = None;
                    cx.notify();
                }))))
            .child(Self::help("Tab moves between fields · Enter saves · Esc cancels. Items without an id are dropped. The whole tree is saved at once; an update is sent with If-Match, so a concurrent change is rejected rather than overwritten."))
    }

    fn ed_rows(
        f: &EdFolder,
        path: &mut Vec<usize>,
        n: &mut usize,
        window: &Window,
        cx: &mut Context<Self>,
        out: &mut Div,
    ) {
        let depth = path.len() as f32;
        let id = |n: &mut usize| {
            *n += 1;
            *n
        };
        let (p_sub, p_item, p_rm) = (path.clone(), path.clone(), path.clone());
        let mut head = div()
            .flex()
            .items_center()
            .gap_2()
            .pl(px(depth * 24.))
            .child(
                div()
                    .w(px(70.))
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child("Folder"),
            )
            .child(div().w(px(260.)).child(Self::input_box(
                &f.name,
                ElementId::from(("dir-name", id(n))),
                window,
            )))
            .child(btn(
                ("dir-add-folder", id(n)),
                "+ Folder",
                false,
                cx.listener(move |this, _, window, cx| {
                    this.with_ed(&p_sub, |f| {
                        f.folders.push(EdFolder {
                            name: Field::new(cx, "", false, "Folder name"),
                            items: vec![],
                            folders: vec![],
                        })
                    });
                    if let Some(nf) = this
                        .x
                        .dir_form
                        .as_mut()
                        .and_then(|x| x.root.at(&p_sub))
                        .and_then(|f| f.folders.last())
                    {
                        nf.name.focus.focus(window);
                    }
                    cx.notify();
                }),
            ))
            .child(btn(
                ("dir-add-item", id(n)),
                "+ Item",
                false,
                cx.listener(move |this, _, window, cx| {
                    this.with_ed(&p_item, |f| {
                        f.items.push(EdItem::from_item(&Item::blank(), cx))
                    });
                    if let Some(ni) = this
                        .x
                        .dir_form
                        .as_mut()
                        .and_then(|x| x.root.at(&p_item))
                        .and_then(|f| f.items.last())
                    {
                        ni.fields[2].focus.focus(window);
                    }
                    cx.notify();
                }),
            ));
        if let Some((last, parent)) = p_rm.split_last().map(|(l, p)| (*l, p.to_vec())) {
            head = head.child(btn(
                ("dir-rm-folder", id(n)),
                "Remove",
                false,
                cx.listener(move |this, _, _, cx| {
                    this.with_ed(&parent, |f| {
                        f.folders.remove(last);
                    });
                    cx.notify();
                }),
            ));
        }
        *out = std::mem::replace(out, div()).child(head);
        for (k, item) in f.items.iter().enumerate() {
            let p = path.clone();
            let row = div()
                .flex()
                .items_center()
                .gap_2()
                .pl(px((depth + 1.) * 24.))
                .child(
                    div()
                        .w(px(70.))
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child("Item"),
                )
                .child(div().w(px(130.)).child(Self::input_box(
                    &item.fields[0],
                    ElementId::from(("dir-ity", id(n))),
                    window,
                )))
                .child(div().w(px(110.)).child(Self::input_box(
                    &item.fields[1],
                    ElementId::from(("dir-ins", id(n))),
                    window,
                )))
                .child(div().w(px(300.)).child(Self::input_box(
                    &item.fields[2],
                    ElementId::from(("dir-iid", id(n))),
                    window,
                )))
                .child(btn(
                    ("dir-rm-item", id(n)),
                    "Remove",
                    false,
                    cx.listener(move |this, _, _, cx| {
                        this.with_ed(&p, |f| {
                            f.items.remove(k);
                        });
                        cx.notify();
                    }),
                ));
            *out = std::mem::replace(out, div()).child(row);
        }
        for (k, sub) in f.folders.iter().enumerate() {
            path.push(k);
            Self::ed_rows(sub, path, n, window, cx, out);
            path.pop();
        }
    }

    /// Run a structural edit on the folder at `path` of the open form.
    fn with_ed(&mut self, path: &[usize], edit: impl FnOnce(&mut EdFolder)) {
        if let Some(f) = self.x.dir_form.as_mut().and_then(|x| x.root.at(path)) {
            edit(f);
        }
    }
}

/// A folder's expand/collapse mark: a small box with a bar (and a second one while collapsed), no text glyph.
pub(crate) fn toggle_mark(open: bool) -> Div {
    let bar = || div().absolute().bg(rgb(TEXT2));
    div()
        .relative()
        .size(px(12.))
        .flex_none()
        .rounded(px(2.))
        .border_1()
        .border_color(rgb(MUTED))
        .child(bar().left(px(2.)).top(px(4.5)).w(px(5.)).h(px(1.)))
        .when(!open, |d| {
            d.child(bar().left(px(4.5)).top(px(2.)).w(px(1.)).h(px(5.)))
        })
}
