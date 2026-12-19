//! The command palette overlay (Ctrl/Cmd+K): type to filter quick actions, Up/Down to move, Enter to run, Esc to close.
//! Commands that need a value switch the input into a prompt for it; "Run saved query", "Switch server" and "New composition" into a
//! filterable list of choices, and Backspace on an empty prompt goes back to the list. The command list and matcher are `palette.rs`.
use super::{
    div, px, rgb, App, Context, Div, ElementId, Explorer, Field, FontWeight, InteractiveElement,
    KeyDownEvent, MouseButton, ParentElement, SharedString, Stateful, StatefulInteractiveElement,
    Styled, View, Window, BG2, BG3, BORDER, MUTED, PRIMARY, TEXT, TEXT2,
};
use crate::palette::{self, Choice, Command, Do, Step, COMMANDS};

pub(crate) const DOCS_URL: &str = "https://openehr-explorer.dev/docs.html";
const VISIBLE_ROWS: usize = 10;

pub struct PaletteUi {
    field: Field,
    /// The command whose value or choice is being asked for.
    pending: Option<&'static Command>,
    choices: Vec<Choice>,
    active: usize,
}

/// What one list row shows.
struct Row {
    label: String,
    detail: Option<String>,
    hint: Option<&'static str>,
    shortcut: Option<&'static str>,
    current: bool,
}

impl PaletteUi {
    fn new(cx: &mut App) -> Self {
        Self {
            field: Field::new(cx, "", false, "Type a command…"),
            pending: None,
            choices: Vec::new(),
            active: 0,
        }
    }

    fn matched_choices(&self) -> Vec<&Choice> {
        palette::filter_choices(&self.field.text, &self.choices)
    }

    fn matched_commands(&self) -> Vec<&'static Command> {
        palette::filter_commands(&self.field.text, COMMANDS)
    }

    fn len(&self) -> usize {
        match self.pending.map(|c| c.step) {
            Some(Step::Pick { .. }) => self.matched_choices().len(),
            Some(_) => 0,
            None => self.matched_commands().len(),
        }
    }
}

impl Explorer {
    pub(crate) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ui = PaletteUi::new(cx);
        ui.field.focus.focus(window);
        self.x.palette = Some(ui);
    }

    pub(crate) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.x.palette.is_some() {
            self.x.palette = None;
            window.focus(&self.root_focus);
        } else {
            self.open_palette(window, cx);
        }
    }

    pub(crate) fn close_palette(&mut self, window: &mut Window) {
        self.x.palette = None;
        window.focus(&self.root_focus);
    }

    /// The list for a `Pick` command, built when the command is chosen.
    fn palette_choices(&self, run: Do) -> Vec<Choice> {
        match run {
            Do::NewComposition => self
                .templates
                .iter()
                .map(|t| Choice {
                    id: t.id.to_string(),
                    label: t.id.to_string(),
                    detail: Some(t.concept.to_string()).filter(|c| !c.is_empty()),
                })
                .collect(),
            Do::RunSavedQuery => {
                let scope = self.server_scope();
                crate::saved_queries::for_server(&self.x.saved, scope.as_deref())
                    .into_iter()
                    .map(|q| Choice {
                        id: q.id.clone(),
                        label: q.name.clone(),
                        detail: Some(
                            q.query
                                .split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" ")
                                .chars()
                                .take(70)
                                .collect(),
                        ),
                    })
                    .collect()
            }
            Do::SwitchServer => self
                .profiles_ui
                .profiles
                .iter()
                .map(|p| Choice {
                    id: p.id.clone(),
                    label: p.name.clone(),
                    detail: Some(if self.active_profile.as_deref() == Some(p.id.as_str()) {
                        format!("{} · active", p.base_url)
                    } else {
                        p.base_url.clone()
                    }),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn palette_rows(&self, ui: &PaletteUi) -> Vec<Row> {
        match ui.pending.map(|c| c.step) {
            Some(Step::Pick { .. }) => ui
                .matched_choices()
                .into_iter()
                .map(|c| Row {
                    label: c.label.clone(),
                    detail: c.detail.clone(),
                    hint: None,
                    shortcut: None,
                    current: ui.pending.is_some_and(|p| p.run == Do::SwitchServer)
                        && self.active_profile.as_deref() == Some(c.id.as_str()),
                })
                .collect(),
            Some(_) => Vec::new(),
            None => ui
                .matched_commands()
                .into_iter()
                .map(|c| Row {
                    label: c.label.to_string(),
                    detail: None,
                    hint: (c.step != Step::Run).then_some("…"),
                    shortcut: c.shortcut,
                    current: false,
                })
                .collect(),
        }
    }

    /// Enter: choose a command, submit a value, or pick an entry.
    fn palette_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ui) = self.x.palette.as_mut() else {
            return;
        };
        match ui.pending {
            None => {
                let Some(&cmd) = ui.matched_commands().get(ui.active) else {
                    return;
                };
                match cmd.step {
                    Step::Run => self.palette_run(cmd, String::new(), window, cx),
                    step => self.palette_begin(cmd, step, window),
                }
            }
            Some(cmd) => match cmd.step {
                Step::Prompt { optional, .. } => {
                    let value = ui.field.text.trim().to_string();
                    if optional || !value.is_empty() {
                        self.palette_run(cmd, value, window, cx);
                    }
                }
                Step::Pick { .. } => {
                    let Some(choice) = ui.matched_choices().get(ui.active).map(|c| c.id.clone())
                    else {
                        return;
                    };
                    self.palette_run(cmd, choice, window, cx);
                }
                Step::Run => {}
            },
        }
    }

    fn palette_begin(&mut self, cmd: &'static Command, step: Step, window: &mut Window) {
        let choices = self.palette_choices(cmd.run);
        let Some(ui) = self.x.palette.as_mut() else {
            return;
        };
        ui.pending = Some(cmd);
        ui.choices = choices;
        ui.field.text.clear();
        ui.field.cursor = 0;
        ui.active = 0;
        ui.field.placeholder = match step {
            Step::Prompt { placeholder, .. } | Step::Pick { placeholder, .. } => placeholder,
            Step::Run => "Type a command…",
        };
        ui.field.focus.focus(window);
    }

    /// Backspace on an empty value goes back to the command list.
    fn palette_back(&mut self) {
        let Some(ui) = self.x.palette.as_mut() else {
            return;
        };
        ui.pending = None;
        ui.choices.clear();
        ui.active = 0;
        ui.field.placeholder = "Type a command…";
    }

    pub(crate) fn palette_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        let paste = if (ks.modifiers.control || ks.modifiers.platform) && ks.key == "v" {
            cx.read_from_clipboard().and_then(|c| c.text())
        } else {
            None
        };
        let Some(ui) = self.x.palette.as_mut() else {
            return;
        };
        let n = ui.len();
        match ks.key.as_str() {
            "escape" => self.close_palette(window),
            "enter" => self.palette_enter(window, cx),
            "down" => ui.active = if n == 0 { 0 } else { (ui.active + 1) % n },
            "up" => ui.active = if n == 0 { 0 } else { (ui.active + n - 1) % n },
            "backspace" if ui.field.text.is_empty() && ui.pending.is_some() => self.palette_back(),
            _ => {
                ui.field.handle_key(ks, paste);
                ui.active = 0;
            }
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn palette_run(
        &mut self,
        cmd: &'static Command,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_palette(window);
        self.analytics.track(
            "command_palette_command_run",
            Some(serde_json::json!({ "command": cmd.id })),
        );
        match cmd.run {
            Do::Goto(view) => self.view = view,
            Do::SearchEhrs => self.palette_search(&value, cx),
            Do::OpenEhr => self.palette_search(&value, cx),
            Do::OpenTemplate => self.palette_open_template(&value, cx),
            Do::NewComposition => self.palette_new_composition(&value, cx),
            Do::RunSavedQuery => {
                self.load_saved_query(&value);
                self.view = View::Aql;
                self.run_query(cx);
            }
            Do::SwitchServer => self.use_profile(&value, cx),
            Do::AddServer => {
                self.view = View::Servers;
                self.open_form(None, cx);
            }
            Do::TestConnection => self.palette_test_connection(cx),
            Do::ToggleSidebar => self.toggle_sidebar(),
            Do::ToggleInspector => self.inspector_cycle(),
            Do::ClearInspector => self.inspector_request_clear(),
            Do::OpenDocs => cx.open_url(DOCS_URL),
        }
    }

    fn palette_search(&mut self, text: &str, cx: &mut Context<Self>) {
        self.view = View::Ehrs;
        let Some(f) = self.search_field.as_mut() else {
            return;
        };
        f.text = text.to_string();
        f.cursor = f.text.chars().count();
        self.on_search_input(cx);
        self.execute_search(cx);
    }

    fn palette_open_template(&mut self, id: &str, cx: &mut Context<Self>) {
        self.view = View::Templates;
        match self.templates.iter().position(|t| t.id.as_ref() == id) {
            Some(i) => self.select_template(i, cx),
            None => self.notify_err(format!("Template {id} is not in this server's list")),
        }
    }

    fn palette_new_composition(&mut self, template: &str, cx: &mut Context<Self>) {
        if self.selected_ehr_ref().is_none() {
            self.view = View::Ehrs;
            self.notify_err("Select an EHR first, then create a composition in it");
            return;
        }
        self.open_compose_create(cx);
        self.compose_pick_template(template.to_string(), cx);
    }

    fn palette_test_connection(&mut self, cx: &mut Context<Self>) {
        self.view = View::Servers;
        match self.active_profile.clone() {
            Some(id) => self.test_profile(&id, cx),
            None => self.notify_err("No server is active"),
        }
    }

    pub(crate) fn palette_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let ui = self.x.palette.as_ref()?;
        let prompt = match ui.pending.map(|c| c.step) {
            Some(Step::Prompt { label, .. }) | Some(Step::Pick { label, .. }) => Some(label),
            _ => None,
        };
        let rows = self.palette_rows(ui);
        let panel = div()
            .id("palette-panel")
            .w(px(560.))
            .flex()
            .flex_col()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BG2))
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(
                        prompt.map(|l| div().text_size(px(12.)).text_color(rgb(PRIMARY)).child(l)),
                    )
                    .child(Self::input_box(
                        &ui.field,
                        ElementId::from("palette-input"),
                        window,
                    )),
            )
            .child(self.palette_list(ui, rows, cx));
        Some(
            div()
                .id("palette")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(90.))
                .bg(gpui::rgba(0x00000099))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.close_palette(window);
                        cx.notify();
                    }),
                )
                .child(panel),
        )
    }

    fn palette_list(&self, ui: &PaletteUi, rows: Vec<Row>, cx: &mut Context<Self>) -> Div {
        let list = div()
            .flex()
            .flex_col()
            .p_1()
            .border_t_1()
            .border_color(rgb(BORDER));
        if rows.is_empty() {
            return list.child(
                div()
                    .px_3()
                    .py_2()
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .child(self.palette_empty_text(ui)),
            );
        }
        let start = ui
            .active
            .saturating_sub(VISIBLE_ROWS - 1)
            .min(rows.len().saturating_sub(VISIBLE_ROWS));
        let mut list = list;
        for (i, row) in rows.into_iter().enumerate().skip(start).take(VISIBLE_ROWS) {
            list = list.child(Self::palette_row(i, row, i == ui.active, cx));
        }
        list
    }

    fn palette_empty_text(&self, ui: &PaletteUi) -> SharedString {
        match ui.pending.map(|c| c.step) {
            Some(Step::Pick { empty, .. }) if ui.choices.is_empty() => empty.into(),
            Some(Step::Pick { .. }) => "No matching entries".into(),
            Some(Step::Prompt { optional, .. }) => {
                if optional {
                    "Press Enter to run (leave empty for all)".into()
                } else {
                    "Type a value and press Enter".into()
                }
            }
            _ => "No matching commands".into(),
        }
    }

    fn palette_row(i: usize, row: Row, active: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(("palette-row", i))
            .flex()
            .items_center()
            .gap_3()
            .h(px(32.))
            .px_3()
            .rounded(px(6.))
            .cursor_pointer()
            .text_size(px(13.))
            .bg(rgb(if active { BG3 } else { BG2 }))
            .text_color(rgb(if active { TEXT } else { TEXT2 }))
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(ui) = this.x.palette.as_mut() {
                    ui.active = i;
                }
                this.palette_enter(window, cx);
                cx.notify();
            }))
            .child(div().child(row.label))
            .children(row.hint.map(|h| div().text_color(rgb(MUTED)).child(h)))
            .children(row.detail.map(|d| {
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child(d)
            }))
            .children(row.current.then(|| {
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(PRIMARY))
                    .child("current")
            }))
            .children(row.shortcut.map(|s| {
                div()
                    .ml_auto()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(s)
            }))
    }
}
