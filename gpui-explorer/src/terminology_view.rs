//! The Terminology browser (a view of its own, like the Tauri one): the four FHIR terminology operations of `terminology.rs` against
//! the effective terminology server (the profile's, else the global setting from Settings). Requests go through the Request
//! Inspector and carry none of the CDR's credentials.

use super::{
    btn, div, is_inspector_shortcut, px, rgb, Context, Div, ElementId, Explorer, Field, FontWeight,
    InteractiveElement, KeyDownEvent, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window, BORDER, MONO, MUTED, PRIMARY, SURFACE, SURFACE_HOVER, TEXT, TEXT2,
};
use crate::net;
use crate::terminology::{self as tx, CodeDescription, Expansion, Validation};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Lookup,
    Expand,
    Validate,
    Subsumes,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Lookup, Tab::Expand, Tab::Validate, Tab::Subsumes];

    fn label(self) -> &'static str {
        match self {
            Tab::Lookup => "Describe a Code",
            Tab::Expand => "Expand a Value Set",
            Tab::Validate => "Validate Membership",
            Tab::Subsumes => "Test Subsumption",
        }
    }

    fn operation(self) -> &'static str {
        match self {
            Tab::Lookup => "CodeSystem/$lookup",
            Tab::Expand => "ValueSet/$expand",
            Tab::Validate => "ValueSet/$validate-code or CodeSystem/$validate-code",
            Tab::Subsumes => "CodeSystem/$subsumes",
        }
    }

    fn blurb(self) -> &'static str {
        match self {
            Tab::Lookup => "Look up a single code and see its preferred term, synonyms, and properties (e.g. parent, inactive).",
            Tab::Expand => "List the concepts that belong to a value set, optionally narrowed by a text filter.",
            Tab::Validate => "Check whether a code is a legal member of a value set, or just a valid code in its code system if you leave the value set blank.",
            Tab::Subsumes => "Compare two codes from the same code system: equivalent, one broader than the other, or unrelated.",
        }
    }

    /// Indexes into `TermUi::fields` this tab uses, in order.
    fn fields(self) -> &'static [usize] {
        match self {
            Tab::Lookup => &[SYSTEM, CODE],
            Tab::Expand => &[VALUESET, FILTER],
            Tab::Validate => &[SYSTEM, CODE, VALUESET],
            Tab::Subsumes => &[SYSTEM, CODE, CODE_B],
        }
    }
}

const SYSTEM: usize = 0;
const CODE: usize = 1;
const CODE_B: usize = 2;
const VALUESET: usize = 3;
const FILTER: usize = 4;
const LABELS: [&str; 5] = [
    "Code system",
    "Code",
    "Code B (Code is Code A)",
    "Value set (canonical URL)",
    "Filter (optional)",
];

pub enum Outcome {
    Describe(CodeDescription),
    Expand(Expansion),
    Validate(Validation),
    Subsumes(String),
}

pub struct TermUi {
    pub tab: Tab,
    pub fields: Vec<Field>,
    pub busy: bool,
    pub err: Option<SharedString>,
    pub out: Option<Outcome>,
    pub req: u64,
}

impl Explorer {
    /// The terminology server in effect: `--terminology` (session override), the profile's own, else the global setting.
    pub fn terminology_server(&self) -> Option<String> {
        let clean = |u: String| Some(u.trim().to_string()).filter(|u| !u.is_empty());
        super::arg("--terminology")
            .and_then(clean)
            .or_else(|| {
                self.server
                    .as_ref()
                    .and_then(|s| s.terminology_url.clone())
                    .and_then(clean)
            })
            .or_else(|| self.settings.terminology_server_url.clone().and_then(clean))
    }

    fn term_ui(&mut self, cx: &mut Context<Self>) -> &mut TermUi {
        if self.x.term.is_none() {
            let f = |cx: &mut Context<Self>, t: &str, p: &'static str| Field::new(cx, t, false, p);
            let fields = vec![
                f(cx, "SNOMED-CT", "e.g. SNOMED-CT, LOINC or a URI"),
                f(cx, "", "e.g. 91302008"),
                f(cx, "", "second code"),
                f(cx, "", "http://hl7.org/fhir/ValueSet/…"),
                f(cx, "", "text to narrow the list"),
            ];
            self.x.term = Some(TermUi {
                tab: Tab::Lookup,
                fields,
                busy: false,
                err: None,
                out: None,
                req: 0,
            });
        }
        self.x.term.as_mut().expect("just created")
    }

    fn term_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
                self.run_terminology(cx);
                cx.notify();
                return;
            }
            _ => {}
        }
        let paste = Self::paste_for(ks, cx);
        let Some(t) = self.x.term.as_mut() else {
            return;
        };
        if let Some(f) = t.fields.iter_mut().find(|f| f.focus.is_focused(window)) {
            f.handle_key(ks, paste);
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn set_term_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        let t = self.term_ui(cx);
        t.tab = tab;
        t.err = None;
        t.out = None;
        t.req += 1;
        t.busy = false;
    }

    fn run_terminology(&mut self, cx: &mut Context<Self>) {
        let Some(base) = self.terminology_server() else {
            self.term_ui(cx).err = Some(
                "No terminology server configured. Set one in Settings, or on this server profile."
                    .into(),
            );
            return;
        };
        let t = self.term_ui(cx);
        if t.busy {
            return;
        }
        let text = |i: usize| t.fields[i].text.trim().to_string();
        let tab = t.tab;
        let (system, code, code_b, value_set, filter) = (
            system_or_empty(&text(SYSTEM)),
            text(CODE),
            text(CODE_B),
            text(VALUESET),
            text(FILTER),
        );
        // What the tab needs before it can run, like the Tauri `canLookup` & co.
        let missing = match tab {
            Tab::Lookup | Tab::Validate if system.is_empty() || code.is_empty() => {
                Some("Enter a code system and a code.")
            }
            Tab::Expand if value_set.is_empty() => {
                Some("Enter a value set URL (or pick one of the presets).")
            }
            Tab::Subsumes if system.is_empty() || code.is_empty() || code_b.is_empty() => {
                Some("Enter a code system and both codes.")
            }
            _ => None,
        };
        if let Some(m) = missing {
            t.err = Some(m.into());
            return;
        }
        t.busy = true;
        t.err = None;
        t.out = None;
        t.req += 1;
        let req = t.req;
        let server = self.server.clone().unwrap_or_else(net::Profile::detached);
        self.analytics.track("terminology_query_run", Some(serde_json::json!({ "operation": match tab { Tab::Lookup => "lookup", Tab::Expand => "expand", Tab::Validate => "validate", Tab::Subsumes => "subsumes" } })));
        self.spawn_net_any(
            cx,
            async move {
                run(
                    &server, &base, tab, &system, &code, &code_b, &value_set, &filter,
                )
                .await
            },
            move |this, res, _cx| {
                let Some(t) = this.x.term.as_mut().filter(|t| t.req == req) else {
                    return;
                };
                t.busy = false;
                match res {
                    Ok(o) => t.out = Some(o),
                    Err(e) => t.err = Some(e.into()),
                }
            },
        );
    }

    pub fn terminology_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let server = self.terminology_server();
        self.term_ui(cx);
        let t = self.x.term.as_ref().expect("initialised above");
        let tab = t.tab;
        let mut tabs = div().flex().gap_2();
        for x in Tab::ALL {
            tabs = tabs.child(btn(
                SharedString::from(format!("term-tab-{}", x.operation())),
                x.label(),
                x == tab,
                cx.listener(move |this, _, _, cx| {
                    this.set_term_tab(x, cx);
                    cx.notify();
                }),
            ));
        }
        let mut form = div().flex().flex_col().gap_3().max_w(px(640.));
        for &i in tab.fields() {
            form = form.child(Self::labelled(
                LABELS[i],
                div().child(Self::input_box(
                    &t.fields[i],
                    ElementId::from(("term-field", i)),
                    window,
                )),
            ));
        }
        if tab == Tab::Expand {
            let mut presets = div().flex().flex_wrap().gap_2();
            for (n, (label, url)) in tx::EXPAND_PRESETS.iter().enumerate() {
                presets = presets.child(btn(
                    ("term-preset", n),
                    *label,
                    false,
                    cx.listener(move |this, _, _, cx| {
                        let t = this.term_ui(cx);
                        t.fields[VALUESET].text = (*url).to_string();
                        t.fields[VALUESET].cursor = url.chars().count();
                        cx.notify();
                    }),
                ));
            }
            form = form.child(Self::labelled("Presets", presets));
        }
        let run = btn(
            "term-run",
            if t.busy { "Running…" } else { "Run" },
            true,
            cx.listener(|this, _, _, cx| {
                this.run_terminology(cx);
                cx.notify();
            }),
        );
        let subtitle = match &server {
            Some(u) => format!("Terminology server: {u}"),
            None => {
                "No terminology server configured. Set one in Settings, or on this server profile."
                    .to_string()
            }
        };
        div()
            .flex_1()
            .p_6()
            .flex()
            .flex_col()
            .gap_3()
            .overflow_hidden()
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.term_key(ev, window, cx)),
            )
            .child(Self::page_title("Terminology", subtitle))
            .child(tabs)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(rgb(PRIMARY))
                            .child(tab.operation()),
                    )
                    .child(Self::help(tab.blurb())),
            )
            .child(form)
            .child(div().flex().child(run))
            .children(
                t.err
                    .clone()
                    .map(|e| div().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(e)),
            )
            .children(t.out.as_ref().map(|o| outcome_view(o, cx)))
    }
}

fn system_or_empty(s: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        tx::system_for(s)
    }
}

#[allow(clippy::too_many_arguments)]
async fn run(
    server: &net::Profile,
    base: &str,
    tab: Tab,
    system: &str,
    code: &str,
    code_b: &str,
    value_set: &str,
    filter: &str,
) -> Result<Outcome, String> {
    let (url, requested) = match tab {
        Tab::Lookup => (tx::lookup_url(base, system, code), system),
        Tab::Expand => (tx::expand_url(base, value_set, filter, 100), value_set),
        Tab::Validate => (tx::validate_url(base, system, code, value_set), system),
        Tab::Subsumes => (tx::subsumes_url(base, system, code, code_b), system),
    };
    let (status, body) = server.terminology_get(&url).await?;
    if !(200..300).contains(&status) {
        return Err(tx::http_error(status, requested, &body));
    }
    Ok(match tab {
        Tab::Lookup => Outcome::Describe(tx::parse_description(&body, system, code)?),
        Tab::Expand => Outcome::Expand(tx::parse_expansion(&body)?),
        Tab::Validate => Outcome::Validate(tx::parse_validation(&body)?),
        Tab::Subsumes => Outcome::Subsumes(tx::parse_subsumption(&body)?),
    })
}

fn kv(k: &str, v: String) -> Div {
    div()
        .flex()
        .gap_3()
        .child(
            div()
                .w(px(150.))
                .flex_none()
                .text_size(px(13.))
                .text_color(rgb(MUTED))
                .child(k.to_string()),
        )
        .child(
            div()
                .text_size(px(13.))
                .font_family(MONO)
                .text_color(rgb(TEXT))
                .child(v),
        )
}

fn outcome_view(o: &Outcome, cx: &mut Context<Explorer>) -> Div {
    let card = div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded(px(6.))
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .max_w(px(900.));
    match o {
        Outcome::Describe(d) => {
            let mut c = card
                .child(kv("System", d.system.clone()))
                .child(kv("Code", d.code.clone()))
                .child(kv(
                    "Preferred term",
                    d.display.clone().unwrap_or_else(|| "—".into()),
                ));
            for s in &d.designations {
                c = c.child(kv("Synonym", s.clone()));
            }
            for (k, v) in &d.properties {
                c = c.child(kv(&format!("Property {k}"), v.clone()));
            }
            c
        }
        Outcome::Validate(v) => {
            let mut c = card.child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if v.result { 0x6ee7a0 } else { 0xff7b7b }))
                    .child(if v.result { "Valid" } else { "Not valid" }),
            );
            if let Some(d) = &v.display {
                c = c.child(kv("Display", d.clone()));
            }
            if let Some(m) = &v.message {
                c = c.child(kv("Message", m.clone()));
            }
            c
        }
        Outcome::Subsumes(o) => card.child(kv("Outcome", o.clone())).child(
            div()
                .text_size(px(13.))
                .text_color(rgb(TEXT2))
                .child(tx::explain_subsumption(o)),
        ),
        Outcome::Expand(e) => {
            let head = format!(
                "{} concept{} shown{}",
                e.concepts.len(),
                if e.concepts.len() == 1 { "" } else { "s" },
                e.total.map_or(String::new(), |t| format!(" of {t}"))
            );
            let mut c = card.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(head));
            for (i, k) in e.concepts.iter().enumerate() {
                let (code, system) = (k.code.clone().unwrap_or_default(), k.system.clone());
                c = c.child(
                    div()
                        .id(("term-concept", i))
                        .flex()
                        .gap_3()
                        .py_1()
                        .px_1()
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // The expansion -> lookup hop of the Tauri browser: describe the clicked concept.
                            let (code, system) = (code.clone(), system.clone());
                            this.describe_concept(system, code, cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(180.))
                                .flex_none()
                                .text_size(px(12.))
                                .font_family(MONO)
                                .text_color(rgb(PRIMARY))
                                .child(k.code.clone().unwrap_or_default()),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(TEXT))
                                .child(k.display.clone().unwrap_or_default()),
                        ),
                );
            }
            div().flex().flex_col().flex_1().min_h_0().child(
                div()
                    .id("term-expansion")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(c),
            )
        }
    }
}

impl Explorer {
    /// Switch to *Describe a Code* for a concept picked from an expansion.
    fn describe_concept(&mut self, system: Option<String>, code: String, cx: &mut Context<Self>) {
        self.set_term_tab(Tab::Lookup, cx);
        let t = self.term_ui(cx);
        if let Some(s) = system {
            t.fields[SYSTEM].cursor = s.chars().count();
            t.fields[SYSTEM].text = s;
        }
        t.fields[CODE].cursor = code.chars().count();
        t.fields[CODE].text = code;
        self.run_terminology(cx);
    }
}
