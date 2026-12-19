//! The composition viewer's *Paths* panel (the Tauri `FlatPathPanel` + `aqlPathsForFlatPaths`): every FLAT key of the open
//! composition with the AQL path of the Web Template node it writes to, filterable, with copy. The path logic is pure and
//! unit-tested; the rest is GPUI glue.

use super::{
    div, ibtn, is_inspector_shortcut, px, rgb, uniform_list, ClipboardItem, Context, Div,
    ElementId, Explorer, Field, FontWeight, InteractiveElement, KeyDownEvent, ParentElement, Range,
    SharedString, StatefulInteractiveElement, Styled, UniformListScrollHandle, Window, BORDER,
    MONO, MUTED, PRIMARY, SURFACE, TEXT, TEXT2,
};
use serde_json::Value;
use std::collections::HashMap;

/// The sorted FLAT keys of a FLAT composition (empty when it is not an object).
pub fn flat_keys(flat: &Value) -> Vec<String> {
    let mut keys: Vec<String> = flat
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

/// Case-insensitive substring filter; the indices of the keys that match (all of them for an empty query).
pub fn filter_indices(keys: &[String], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    keys.iter()
        .enumerate()
        .filter(|(_, k)| q.is_empty() || k.to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect()
}

/// A node's field, camelCase first, then Better's snake_case.
fn field<'a>(node: &'a Value, camel: &str, snake: &str) -> Option<&'a str> {
    node.get(camel)
        .or_else(|| node.get(snake))
        .and_then(Value::as_str)
}

/// The AQL path of the Web Template node a FLAT key writes to; `None` when the template has no such node (e.g. `ctx/…`).
/// Occurrence indexes (`:0`) and attribute suffixes (`|magnitude`) are ignored. Port of `findByFlatPath`.
pub fn aql_path_for(tree: &Value, flat_key: &str) -> Option<String> {
    let mut segments = flat_key
        .split('|')
        .next()?
        .split('/')
        .map(|s| match s.rsplit_once(':') {
            Some((head, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => head,
            _ => s,
        });
    if field(tree, "id", "id") != segments.next() {
        return None;
    }
    let mut node = tree;
    for seg in segments {
        node = node
            .get("children")?
            .as_array()?
            .iter()
            .find(|c| field(c, "id", "id") == Some(seg))?;
    }
    field(node, "aqlPath", "aql_path")
        .filter(|p| !p.is_empty())
        .map(String::from)
}

/// `aql_path_for` for many keys.
pub fn aql_paths(tree: &Value, keys: &[String]) -> HashMap<String, String> {
    keys.iter()
        .filter_map(|k| aql_path_for(tree, k).map(|p| (k.clone(), p)))
        .collect()
}

/// Panel state; reset whenever another composition is opened.
pub struct PathsUi {
    pub open: bool,
    pub filter: Option<Field>,
    pub keys: Vec<String>,
    pub shown: Vec<usize>,
    pub tree: Option<Value>,
    pub aql: HashMap<String, String>,
    pub tpl_err: Option<SharedString>,
    pub scroll: UniformListScrollHandle,
}

impl PathsUi {
    pub fn new() -> Self {
        Self {
            open: false,
            filter: None,
            keys: Vec::new(),
            shown: Vec::new(),
            tree: None,
            aql: HashMap::new(),
            tpl_err: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    fn refilter(&mut self) {
        let q = self
            .filter
            .as_ref()
            .map(|f| f.text.clone())
            .unwrap_or_default();
        self.shown = filter_indices(&self.keys, &q);
    }

    fn recompute(&mut self) {
        self.aql = self
            .tree
            .as_ref()
            .map(|t| aql_paths(t, &self.keys))
            .unwrap_or_default();
    }
}

impl Explorer {
    /// A new composition was opened: forget the previous one's paths (the panel stays open if it was).
    pub fn reset_paths(&mut self) {
        let open = self.x.paths.open;
        let filter = self.x.paths.filter.take();
        self.x.paths = PathsUi::new();
        self.x.paths.open = open;
        self.x.paths.filter = filter;
    }

    /// The FLAT composition arrived (or is the demo one).
    pub fn set_flat_paths(&mut self, flat: &Value) {
        self.x.paths.keys = flat_keys(flat);
        self.x.paths.recompute();
        self.x.paths.refilter();
    }

    fn toggle_paths(&mut self, cx: &mut Context<Self>) {
        self.x.paths.open = !self.x.paths.open;
        if !self.x.paths.open {
            return;
        }
        if self.x.paths.filter.is_none() {
            self.x.paths.filter = Some(Field::new(cx, "", false, "Filter paths…"));
        }
        self.load_paths_template(cx);
    }

    /// The AQL paths need the composition's Web Template (one request per opened composition, only while the panel is open).
    pub fn load_paths_template(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        if !self.x.paths.open || self.x.paths.tree.is_some() {
            return;
        }
        let Some(tpl) = self
            .comp_sel
            .and_then(|i| self.comps.get(i))
            .map(|c| c.template.to_string())
            .filter(|t| !t.is_empty())
        else {
            return;
        };
        let req = self.comp_req;
        self.spawn_net(
            cx,
            async move { server.web_template_tree(&tpl).await },
            move |this, res, _cx| {
                if this.comp_req != req {
                    return;
                }
                match res {
                    Ok(tree) => {
                        this.x.paths.tree = Some(tree);
                        this.x.paths.tpl_err = None;
                        this.x.paths.recompute();
                    }
                    Err(e) => this.x.paths.tpl_err = Some(e.into()),
                }
            },
        );
    }

    fn paths_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if is_inspector_shortcut(ks) {
            return;
        }
        let paste = Self::paste_for(ks, cx);
        let Some(f) = self
            .x
            .paths
            .filter
            .as_mut()
            .filter(|f| f.focus.is_focused(window))
        else {
            return;
        };
        if ks.key == "escape" {
            f.text.clear();
            f.cursor = 0;
        } else {
            f.handle_key(ks, paste);
        }
        self.x.paths.refilter();
        cx.notify();
        cx.stop_propagation();
    }

    pub fn paths_button(&self, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        ibtn(
            "comp-paths",
            "paths",
            if self.x.paths.open {
                "Hide paths"
            } else {
                "Show paths"
            },
            self.x.paths.open,
            cx.listener(|this, _, _, cx| {
                this.toggle_paths(cx);
                cx.notify();
            }),
        )
    }

    fn copy_path(&mut self, text: String, what: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.notify_ok(format!("Copied {what}"));
    }

    /// The panel (nothing while closed).
    pub fn paths_panel(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let p = &self.x.paths;
        if !p.open {
            return None;
        }
        let list = uniform_list(
            "comp-paths-list",
            p.shown.len(),
            cx.processor(|this, range: Range<usize>, _w, cx| {
                range
                    .map(|row| {
                        let key = this.x.paths.keys[this.x.paths.shown[row]].clone();
                        let aql = this.x.paths.aql.get(&key).cloned();
                        let (k2, a2) = (key.clone(), aql.clone());
                        let mut item = div()
                            .id(("flat-path", row))
                            .w_full()
                            .h(px(46.))
                            .px_3()
                            .py_1()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(super::SURFACE_HOVER)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_path(k2.clone(), "FLAT path", cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_family(MONO)
                                    .text_color(rgb(TEXT))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(key),
                            );
                        if let Some(a) = a2 {
                            item = item.child(
                                div()
                                    .text_size(px(10.))
                                    .font_family(MONO)
                                    .text_color(rgb(TEXT2))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(format!("AQL {a}")),
                            );
                        }
                        item
                    })
                    .collect()
            }),
        )
        .track_scroll(p.scroll.clone())
        .w_full()
        .flex_1();
        let note = match (&p.tpl_err, self.server.is_some(), p.tree.is_some()) {
            (Some(e), _, _) => format!("AQL paths unavailable: {e}"),
            (None, false, _) => "AQL paths need a server (no demo template).".to_string(),
            (None, true, false) => "Loading the Web Template for the AQL paths…".to_string(),
            _ => format!(
                "{} of {} keys · click a row to copy its FLAT path",
                p.shown.len(),
                p.keys.len()
            ),
        };
        Some(
            div()
                .w(px(380.))
                .flex_none()
                .flex()
                .flex_col()
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(SURFACE))
                .overflow_hidden()
                .on_key_down(
                    cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        this.paths_key(ev, window, cx)
                    }),
                )
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(PRIMARY))
                                .child("FLAT paths"),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(p.keys.len().to_string()),
                        ),
                )
                .children(p.filter.as_ref().map(|f| {
                    div().px_2().pb_2().child(Self::input_box(
                        f,
                        ElementId::from("flat-path-filter"),
                        window,
                    ))
                }))
                .child(
                    div()
                        .px_3()
                        .pb_1()
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child(note),
                )
                .child(list),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tree() -> Value {
        json!({ "id": "vital_signs", "aqlPath": "", "children": [
            { "id": "context", "aqlPath": "/context", "children": [{ "id": "start_time", "aqlPath": "/context/start_time" }] },
            { "id": "vital_signs", "aqlPath": "/content[openEHR-EHR-OBSERVATION.vital_signs.v2]", "children": [
                { "id": "systolic", "aqlPath": "/content[x]/data/events/data/items[at0004]/value" } ] } ] })
    }

    #[test]
    fn flat_keys_are_sorted() {
        assert_eq!(
            flat_keys(&json!({ "b": 1, "a": 2, "c": 3 })),
            vec!["a", "b", "c"]
        );
        assert!(flat_keys(&json!([1])).is_empty());
    }

    #[test]
    fn filters_case_insensitively() {
        let k = vec![
            "Vital/Systolic".to_string(),
            "vital/diastolic".to_string(),
            "ctx/language".to_string(),
        ];
        assert_eq!(filter_indices(&k, ""), vec![0, 1, 2]);
        assert_eq!(filter_indices(&k, "SYSTOLIC"), vec![0]);
        assert_eq!(filter_indices(&k, " vital "), vec![0, 1]);
        assert!(filter_indices(&k, "nope").is_empty());
    }

    #[test]
    fn resolves_flat_keys_to_aql_paths() {
        let t = tree();
        assert_eq!(
            aql_path_for(&t, "vital_signs/context/start_time").as_deref(),
            Some("/context/start_time")
        );
        // `:0` occurrence indexes and `|attribute` suffixes are ignored.
        assert_eq!(
            aql_path_for(&t, "vital_signs/vital_signs:0/systolic:1|magnitude").as_deref(),
            Some("/content[x]/data/events/data/items[at0004]/value")
        );
        assert_eq!(
            aql_path_for(&t, "vital_signs/vital_signs").as_deref(),
            Some("/content[openEHR-EHR-OBSERVATION.vital_signs.v2]")
        );
    }

    #[test]
    fn unknown_or_pathless_keys_have_no_aql_path() {
        let t = tree();
        assert_eq!(aql_path_for(&t, "ctx/language"), None);
        assert_eq!(aql_path_for(&t, "vital_signs/nope"), None);
        // The root's own path is empty, which is "none".
        assert_eq!(aql_path_for(&t, "vital_signs"), None);
    }

    #[test]
    fn reads_better_snake_case_templates() {
        let t = json!({ "id": "x", "children": [{ "id": "a", "aql_path": "/content[y]" }] });
        assert_eq!(aql_path_for(&t, "x/a").as_deref(), Some("/content[y]"));
    }

    #[test]
    fn maps_many_keys() {
        let keys = vec![
            "vital_signs/context/start_time".to_string(),
            "ctx/language".to_string(),
        ];
        let m = aql_paths(&tree(), &keys);
        assert_eq!(m.len(), 1);
        assert_eq!(m["vital_signs/context/start_time"], "/context/start_time");
    }
}
