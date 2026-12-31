//! Directory revision history in the EHR detail (the Tauri *History* and *At time* panels): list the DIRECTORY's versions and open
//! one read-only, or look it up as of a UTC date and time (`?version_at_time=`). A preview never touches the live directory, so
//! editing and deleting keep acting on the current version; *Back to current* leaves the preview.

use super::{
    btn, px, rgb, Context, Div, ElementId, Explorer, Field, InteractiveElement, KeyDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div,
    BG3, MONO, MUTED, SURFACE, TEXT, TEXT2,
};
use crate::directory::{self, Folder};
use crate::net;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Closed,
    History,
    AtTime,
}

/// A historical directory being shown instead of the current one.
pub struct Preview {
    pub label: String,
    pub folder: Option<Folder>,
}

#[derive(Default)]
pub struct DirHist {
    pub panel: Panel,
    pub rows: Vec<net::VersionRow>,
    pub loading: bool,
    pub loaded: bool,
    pub err: Option<SharedString>,
    pub at: Option<Field>,
    pub at_err: Option<SharedString>,
    pub preview: Option<Preview>,
    pub preview_loading: bool,
    /// Bumped on every preview request so an older answer cannot replace a newer one.
    pub seq: u64,
}

/// `2026-08-20 09:15`, `2026-08-20T09:15:30` or `2026-08-20T09:15:30Z` → `2026-08-20T09:15:30Z` (the time is read as UTC).
pub fn parse_at_time(input: &str) -> Result<String, String> {
    let bad = || "Enter a UTC date and time like 2026-08-20 09:15".to_string();
    let s = input.trim().trim_end_matches(['Z', 'z']);
    let (date, time) = s.split_once(['T', ' ']).ok_or_else(bad)?;
    let num = |t: &str, len: usize| (t.len() == len && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse::<u32>().ok()).flatten();
    let d: Vec<&str> = date.split('-').collect();
    let t: Vec<&str> = time.trim().split(':').collect();
    if d.len() != 3 || !(2..=3).contains(&t.len()) {
        return Err(bad());
    }
    let (y, mo, da) = (num(d[0], 4).ok_or_else(bad)?, num(d[1], 2).ok_or_else(bad)?, num(d[2], 2).ok_or_else(bad)?);
    let (h, mi) = (num(t[0], 2).ok_or_else(bad)?, num(t[1], 2).ok_or_else(bad)?);
    let se = match t.get(2) {
        Some(x) => num(x, 2).ok_or_else(bad)?,
        None => 0,
    };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) || h > 23 || mi > 59 || se > 59 {
        return Err(bad());
    }
    Ok(format!("{y:04}-{mo:02}-{da:02}T{h:02}:{mi:02}:{se:02}Z"))
}

impl Explorer {
    pub fn reset_dir_history(&mut self) {
        self.x.dir.hist = DirHist::default();
    }

    fn toggle_dir_panel(&mut self, p: Panel, window: &mut Window, cx: &mut Context<Self>) {
        let h = &mut self.x.dir.hist;
        h.panel = if h.panel == p { Panel::Closed } else { p };
        match h.panel {
            Panel::History if !h.loaded && !h.loading => self.load_dir_history(cx),
            Panel::AtTime => {
                let f = self.x.dir.hist.at.get_or_insert_with(|| Field::new(cx, "", false, "UTC, e.g. 2026-08-20 09:15"));
                f.focus.focus(window);
            }
            _ => {}
        }
    }

    fn load_dir_history(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else { return };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else { return };
        self.x.dir.hist.loading = true;
        let req = self.ehr_req;
        self.spawn_net(cx, async move { server.directory_versions(&ehr).await }, move |this, res, _cx| {
            if this.ehr_req != req {
                return;
            }
            let h = &mut this.x.dir.hist;
            h.loading = false;
            h.loaded = true;
            match res {
                Ok(v) => h.rows = v,
                Err(e) => h.err = Some(e.into()),
            }
        });
    }

    /// Show the directory of `version` (by uid) or as of `at_time`, read-only.
    fn preview_directory(&mut self, label: String, version: Option<String>, at_time: Option<String>, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else { return };
        let Some(ehr) = self.selected_ehr_ref().map(|e| e.id.to_string()) else { return };
        let h = &mut self.x.dir.hist;
        h.seq += 1;
        let seq = h.seq;
        h.preview_loading = true;
        h.preview = Some(Preview { label, folder: None });
        let req = self.ehr_req;
        self.spawn_net(cx, async move { server.directory_at(&ehr, version.as_deref(), at_time.as_deref()).await }, move |this, res, _cx| {
            let h = &mut this.x.dir.hist;
            if this.ehr_req != req || h.seq != seq {
                return;
            }
            h.preview_loading = false;
            match res {
                Ok(Some(v)) => {
                    if let Some(p) = h.preview.as_mut() {
                        p.folder = Some(directory::parse(&v));
                    }
                }
                Ok(None) => {
                    h.preview = None;
                    h.at_err = Some("The directory did not exist at that time.".into());
                }
                Err(e) => {
                    h.preview = None;
                    h.at_err = Some(e.into());
                }
            }
        });
    }

    fn back_to_current_directory(&mut self) {
        let h = &mut self.x.dir.hist;
        h.seq += 1;
        h.preview = None;
        h.preview_loading = false;
    }

    fn submit_dir_at_time(&mut self, cx: &mut Context<Self>) {
        let text = self.x.dir.hist.at.as_ref().map(|f| f.text.clone()).unwrap_or_default();
        match parse_at_time(&text) {
            Ok(t) => {
                self.x.dir.hist.at_err = None;
                self.preview_directory(format!("as of {t}"), None, Some(t), cx);
            }
            Err(e) => self.x.dir.hist.at_err = Some(e.into()),
        }
    }

    fn dir_at_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if super::is_inspector_shortcut(ks) {
            return;
        }
        let paste = Self::paste_for(ks, cx);
        let Some(f) = self.x.dir.hist.at.as_mut().filter(|f| f.focus.is_focused(window)) else { return };
        if ks.key == "enter" {
            self.submit_dir_at_time(cx);
        } else {
            f.handle_key(ks, paste);
        }
        cx.notify();
        cx.stop_propagation();
    }

    /// The *History* / *At time* toggles.
    pub fn directory_history_buttons(&self, cx: &mut Context<Self>) -> Div {
        let p = self.x.dir.hist.panel;
        div().flex().gap_2()
            .child(btn("dir-history", "History", p == Panel::History, cx.listener(|this, _, w, cx| {
                this.toggle_dir_panel(Panel::History, w, cx);
                cx.notify();
            })))
            .child(btn("dir-at-time", "At time", p == Panel::AtTime, cx.listener(|this, _, w, cx| {
                this.toggle_dir_panel(Panel::AtTime, w, cx);
                cx.notify();
            })))
    }

    /// The open panel under the buttons, plus the banner while a historical version is shown.
    pub fn directory_history_panel(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let h = &self.x.dir.hist;
        let note = |t: String, c: u32| div().text_size(px(12.)).text_color(rgb(c)).child(t);
        let mut col = div().flex().flex_col().gap_1();
        if let Some(p) = &h.preview {
            col = col.child(
                div().flex().items_center().gap_3().pb_1().text_size(px(12.)).text_color(rgb(TEXT2))
                    .child(if h.preview_loading { format!("Loading {}…", p.label) } else { format!("Viewing {}", p.label) })
                    .child(btn("dir-back", "Back to current", true, cx.listener(|this, _, _, cx| {
                        this.back_to_current_directory();
                        cx.notify();
                    }))),
            );
        }
        match h.panel {
            Panel::Closed => col,
            Panel::History => col.child(self.dir_history_rows(cx)),
            Panel::AtTime => {
                let Some(f) = &h.at else { return col };
                col.child(
                    div().flex().items_center().gap_2()
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.dir_at_key(ev, window, cx)))
                        .child(div().w(px(260.)).child(Self::input_box(f, ElementId::from("dir-at-input"), window)))
                        .child(btn("dir-at-go", "Show", true, cx.listener(|this, _, _, cx| {
                            this.submit_dir_at_time(cx);
                            cx.notify();
                        }))),
                )
                .children(h.at_err.as_ref().map(|e| note(e.to_string(), 0xff7b7b)))
                .child(note("Time is read as UTC; shows the version that was current then.".into(), MUTED))
            }
        }
    }

    fn dir_history_rows(&self, cx: &mut Context<Self>) -> Div {
        let h = &self.x.dir.hist;
        let note = |t: String, c: u32| div().text_size(px(12.)).text_color(rgb(c)).child(t);
        if h.loading {
            return div().child(note("Loading…".into(), MUTED));
        }
        if let Some(e) = &h.err {
            return div().child(note(format!("Version history unavailable: {e}"), 0xff7b7b));
        }
        if h.rows.is_empty() {
            return div().child(note("The server reported no versions.".into(), MUTED));
        }
        let latest = net::latest_version_index(&h.rows);
        let mut col = div().flex().flex_col().gap_1();
        for (i, v) in h.rows.iter().enumerate() {
            let id = v.version_id.clone();
            let is_current = self.x.dir.uid.as_deref() == Some(id.as_str());
            let short = id.split_once("::").map_or(id.as_str(), |(_, r)| r).to_string();
            let label = if i == latest { format!("{short}  (latest)") } else { short };
            let shown = self.x.dir.hist.preview.as_ref().is_some_and(|p| p.label == format!("version {id}"));
            let dash = |o: &Option<String>| o.clone().unwrap_or_else(|| "—".into());
            let cell = |w: f32, t: String| div().w(px(w)).flex_none().px_2().whitespace_nowrap().text_ellipsis().overflow_hidden().child(t);
            col = col.child(
                div().id(("dir-ver", i)).flex().w_full().overflow_hidden().h(px(28.)).items_center().rounded(px(4.)).cursor_pointer().text_size(px(12.)).text_color(rgb(TEXT))
                    .bg(rgb(if shown { BG3 } else { SURFACE })).hover(|s| s.bg(rgb(BG3)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_current {
                            this.back_to_current_directory();
                        } else {
                            this.preview_directory(format!("version {id}"), Some(id.clone()), None, cx);
                        }
                        cx.notify();
                    }))
                    .child(div().flex_1().min_w_0().px_2().whitespace_nowrap().text_ellipsis().overflow_hidden().font_family(MONO).child(label))
                    .child(cell(100., dash(&v.change_type)))
                    .child(cell(130., dash(&v.committer)))
                    .child(cell(170., dash(&v.time_committed))),
            );
        }
        col.child(note("Click a version to view it.".into(), MUTED))
    }
}

#[cfg(test)]
mod tests {
    use super::parse_at_time;

    #[test]
    fn reads_the_common_spellings_as_utc() {
        assert_eq!(parse_at_time("2026-08-20 09:15").unwrap(), "2026-08-20T09:15:00Z");
        assert_eq!(parse_at_time(" 2026-08-20T09:15:30 ").unwrap(), "2026-08-20T09:15:30Z");
        assert_eq!(parse_at_time("2026-08-20T09:15:30Z").unwrap(), "2026-08-20T09:15:30Z");
    }

    #[test]
    fn rejects_malformed_or_out_of_range_input() {
        for bad in ["", "2026-08-20", "20-08-2026 09:15", "2026-13-01 00:00", "2026-08-20 24:00", "2026-08-20 09:60", "2026-08-20 9:15", "x"] {
            assert!(parse_at_time(bad).is_err(), "{bad}");
        }
    }
}
