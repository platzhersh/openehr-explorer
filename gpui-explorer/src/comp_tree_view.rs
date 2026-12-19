//! The composition screen's Tree tab: a collapsible view of the structured composition (see `comp_tree`).
use super::{
    btn, div, px, rgb, uniform_list, Context, Div, Explorer, FluentBuilder, FontWeight,
    InteractiveElement, ParentElement, Range, StatefulInteractiveElement, Styled, BORDER, MONO,
    MUTED, PRIMARY, SURFACE_HOVER, TEXT, TEXT2,
};
use crate::comp_tree::{self, Kind, Leaf, Row};
use std::collections::HashSet;

#[derive(Default)]
pub struct TreeUi {
    pub value: Option<serde_json::Value>,
    pub closed: HashSet<String>,
    pub rows: Vec<Row>,
}

impl TreeUi {
    pub fn refresh(&mut self) {
        self.rows = self
            .value
            .as_ref()
            .map(|v| comp_tree::rows(v, &self.closed))
            .unwrap_or_default();
    }
}

impl Explorer {
    /// Store a freshly loaded structured composition (JSON lines and the tree both derive from it).
    pub(crate) fn set_comp_value(&mut self, v: &serde_json::Value) {
        self.comp_json = Self::json_lines(v);
        self.x.tree.value = Some(v.clone());
        self.x.tree.closed.clear();
        self.x.tree.refresh();
    }

    pub(crate) fn clear_comp_value(&mut self) {
        self.comp_json.clear();
        self.x.tree = TreeUi::default();
    }

    fn tree_toggle(&mut self, path: &str) {
        if !self.x.tree.closed.remove(path) {
            self.x.tree.closed.insert(path.to_string());
        }
        self.x.tree.refresh();
    }

    pub(crate) fn tree_body(&self, cx: &mut Context<Self>) -> Div {
        let n = self.x.tree.rows.len();
        let bar = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(btn(
                "tree-expand",
                "Expand all",
                false,
                cx.listener(|this, _, _, cx| {
                    this.x.tree.closed.clear();
                    this.x.tree.refresh();
                    cx.notify();
                }),
            ))
            .child(btn(
                "tree-collapse",
                "Collapse all",
                false,
                cx.listener(|this, _, _, cx| {
                    let all = this
                        .x
                        .tree
                        .value
                        .as_ref()
                        .map(comp_tree::branch_paths)
                        .unwrap_or_default();
                    this.x.tree.closed = all.into_iter().filter(|p| !p.is_empty()).collect();
                    this.x.tree.refresh();
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(format!("{n} rows")),
            );
        let list = uniform_list(
            "comp-tree",
            n,
            cx.processor(|this, range: Range<usize>, _w, cx| {
                range.map(|i| this.tree_row(i, cx)).collect()
            }),
        )
        .w_full()
        .flex_1();
        div().flex().flex_col().flex_1().child(bar).child(list)
    }

    fn tree_row(&self, i: usize, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let row = &self.x.tree.rows[i];
        let base = div()
            .id(("tree-row", i))
            .flex()
            .items_center()
            .gap_2()
            .h(px(24.))
            .pl(px(12. + row.depth as f32 * 16.))
            .whitespace_nowrap()
            .text_size(px(12.))
            .font_family(MONO);
        match &row.kind {
            Kind::Branch { open, count, tag } => {
                self.tree_branch(base, row, (*open, *count, tag), cx)
            }
            Kind::Leaf { text, kind } => base
                .child(div().w(px(12.)))
                .child(
                    div()
                        .text_color(rgb(TEXT2))
                        .child(format!("{}:", row.label)),
                )
                .child(
                    div()
                        .text_color(rgb(leaf_colour(*kind)))
                        .child(text.clone()),
                ),
        }
    }

    fn tree_branch(
        &self,
        base: gpui::Stateful<Div>,
        row: &Row,
        (open, count, tag): (bool, usize, &String),
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let path = row.path.clone();
        base.cursor_pointer()
            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.tree_toggle(&path);
                cx.notify();
            }))
            .child(crate::directory_view::toggle_mark(open))
            .child(
                div()
                    .text_color(rgb(TEXT))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.label.clone()),
            )
            .child(div().text_color(rgb(MUTED)).child(count.to_string()))
            .when(!tag.is_empty(), |d| {
                d.child(div().text_color(rgb(PRIMARY)).child(tag.clone()))
            })
    }
}

fn leaf_colour(kind: Leaf) -> u32 {
    match kind {
        Leaf::Str => 0x9ece6a,
        Leaf::Num => 0xe0af68,
        Leaf::Lit => 0xbb9af7,
    }
}
