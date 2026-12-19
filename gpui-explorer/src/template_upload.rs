//! Uploading an OPT (the Tauri "Upload Template" flow): pick or type a file path, upload it, and when the template already
//! exists ask before replacing it (EHRBase's admin `PUT`). The pure rules (template id, which server can overwrite, messages)
//! mirror `useTemplateUpload.ts` / `templateOverwrite.ts` and are unit-tested; the rest is GPUI glue.

use super::{
    btn, div, is_inspector_shortcut, net, px, rgb, Context, Div, ElementId, Explorer, Field,
    InteractiveElement, KeyDownEvent, ParentElement, SharedString, Styled, Window, MUTED, TEXT,
};
use crate::profiles::ServerType;

const EXISTS: &str = "A template with this ID already exists on the server.";

/// `<template_id><value>…</value></template_id>` of an OPT, tolerating namespace prefixes and entities (like the Tauri
/// `extract_template_id`). `None` when absent or empty.
pub fn template_id(xml: &str) -> Option<String> {
    let local = |tag: &str| -> String {
        tag.trim_matches(|c| c == '<' || c == '>' || c == '/')
            .split_whitespace()
            .next()
            .unwrap_or("")
            .rsplit(':')
            .next()
            .unwrap_or("")
            .to_string()
    };
    let mut rest = xml;
    let (mut in_id, mut in_value, mut out) = (false, false, String::new());
    while let Some(lt) = rest.find('<') {
        if in_value {
            out.push_str(&rest[..lt]);
        }
        rest = &rest[lt..];
        if let Some(cdata) = rest.strip_prefix("<![CDATA[") {
            let end = cdata.find("]]>")?;
            if in_value {
                out.push_str(&cdata[..end]);
            }
            rest = &cdata[end + 3..];
            continue;
        }
        let gt = rest.find('>')?;
        let tag = &rest[..=gt];
        rest = &rest[gt + 1..];
        let (closing, name) = (tag.starts_with("</"), local(tag));
        match (name.as_str(), closing) {
            ("template_id", false) => in_id = true,
            ("value", false) if in_id => in_value = true,
            ("value", true) if in_value => {
                let id = unescape(out.trim());
                return Some(id).filter(|s| !s.is_empty());
            }
            _ => {}
        }
    }
    None
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Only EHRBase has a verified way to replace a template (`PUT /rest/admin/template/{id}`).
pub fn supports_overwrite(t: ServerType) -> bool {
    t == ServerType::Ehrbase
}

/// Whether a plain upload under an existing id may silently replace it (so the user is asked first). FerroEHR templates are
/// immutable and Better versions them, so asking is pointless there.
pub fn duplicate_may_replace(t: ServerType) -> bool {
    !matches!(t, ServerType::FerroEhr | ServerType::BetterPlatform)
}

/// What to say when a duplicate is refused on a server that cannot overwrite.
pub fn duplicate_without_overwrite_message(t: ServerType) -> String {
    match t {
        ServerType::FerroEhr => format!("{EXISTS} FerroEHR templates are immutable, so it can't be overwritten: upload it under a new template ID or version, or have an admin delete the old one first (only possible if no composition uses it)."),
        ServerType::BetterPlatform => "An identical template with this ID is already installed on the server, so nothing changed. Better versions templates: uploading a changed template under the same ID adds a new active version.".to_string(),
        _ => format!("{EXISTS} Overwriting isn't supported for this server type; remove the existing template on the server first."),
    }
}

/// Explanation of a failed EHRBase overwrite (same table as the Tauri `ehrbase_overwrite_error`).
pub fn overwrite_error(status: u16, body: &str) -> String {
    let reason = match status {
        401 => "the server rejected the credentials; overwriting uses the admin credentials of the server profile",
        403 => "the account needs the EHRbase admin role; add admin credentials to the server profile",
        404 => "EHRbase did not find the template, or its Admin API is not enabled; if this server is not EHRbase, check the server type in its profile",
        422 => "EHRbase cannot replace a template that is used by at least one composition",
        _ => return format!("Overwrite failed (HTTP {status}): {body}"),
    };
    let said: String = body.trim().chars().take(200).collect();
    if said.is_empty() {
        format!("Overwrite failed (HTTP {status}): {reason}")
    } else {
        format!("Overwrite failed (HTTP {status}): {reason}. Server said: {said}")
    }
}

/// A duplicate held back until the user decides. `replace_first`: it was spotted in the template list before any request, so
/// a confirmed upload tries a plain upload first (some servers replace on that) and only then the vendor overwrite.
#[derive(Clone)]
pub struct Pending {
    pub text: String,
    pub id: Option<String>,
    pub replace_first: bool,
}

#[derive(Clone, Copy, Default)]
struct Opts {
    overwrite: bool,
    replace_confirmed: bool,
}

pub struct TplUpload {
    pub path: Field,
    pub busy: bool,
    pub status: Option<SharedString>,
    pub error: Option<SharedString>,
    pub pending: Option<Pending>,
    /// Bumped by every attempt and by closing the panel: only the newest attempt may update the panel.
    pub seq: u64,
}

impl Explorer {
    pub fn toggle_upload_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.x.upload.take().is_some() {
            return;
        }
        let path = Field::new(cx, "", false, "Path to an .opt / .xml file");
        path.focus.focus(window);
        self.x.upload = Some(TplUpload {
            path,
            busy: false,
            status: None,
            error: None,
            pending: None,
            seq: 0,
        });
    }

    fn upload_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if is_inspector_shortcut(ks) {
            return;
        }
        let paste = Self::paste_for(ks, cx);
        let Some(u) = self.x.upload.as_mut() else {
            return;
        };
        match ks.key.as_str() {
            "enter" => self.upload_from_path(cx),
            "escape" => self.x.upload = None,
            _ if u.path.focus.is_focused(window) => {
                u.path.handle_key(ks, paste);
                u.error = None;
            }
            _ => return,
        }
        cx.notify();
        cx.stop_propagation();
    }

    /// Native "open file" dialog; the chosen path lands in the field (and is uploaded straight away).
    fn choose_opt_file(&mut self, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.await {
                if let Some(p) = paths.into_iter().next() {
                    this.update(cx, |this, cx| {
                        if let Some(u) = this.x.upload.as_mut() {
                            u.path.text = p.display().to_string();
                            u.path.cursor = u.path.text.chars().count();
                        }
                        this.upload_from_path(cx);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn upload_from_path(&mut self, cx: &mut Context<Self>) {
        let Some(u) = self.x.upload.as_mut() else {
            return;
        };
        if u.busy {
            return;
        }
        let path = u.path.text.trim().to_string();
        if path.is_empty() {
            u.error = Some("Enter or choose the path of an OPT file.".into());
            return;
        }
        u.busy = true;
        u.error = None;
        u.status = None;
        u.pending = None;
        u.seq += 1;
        let seq = u.seq;
        let read = net::runtime().spawn_blocking(move || {
            std::fs::read_to_string(&path).map_err(|e| format!("Could not read {path}: {e}"))
        });
        self.spawn_net(
            cx,
            async move { read.await.map_err(|e| e.to_string())? },
            move |this, res, cx| {
                if this.x.upload.as_ref().is_none_or(|u| u.seq != seq) {
                    return;
                }
                match res {
                    Ok(text) => this.upload_text(text, Opts::default(), cx),
                    Err(e) => this.upload_failed(e),
                }
            },
        );
    }

    fn upload_failed(&mut self, e: impl Into<SharedString>) {
        if let Some(u) = self.x.upload.as_mut() {
            u.busy = false;
            u.error = Some(e.into());
        }
    }

    /// One upload attempt (after the file was read), including the "already exists" decision.
    fn upload_text(&mut self, text: String, opts: Opts, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            self.upload_failed("Connect to a server to upload templates.");
            return;
        };
        let Some(u) = self.x.upload.as_mut() else {
            return;
        };
        u.seq += 1;
        u.busy = true;
        u.error = None;
        u.pending = None;
        let seq = u.seq;
        let ty = server.server_type();
        let id = template_id(&text);
        let listed = id
            .as_ref()
            .is_some_and(|id| self.templates.iter().any(|t| t.id.as_ref() == id.as_str()));
        if !opts.overwrite && !opts.replace_confirmed && duplicate_may_replace(ty) && listed {
            if let Some(u) = self.x.upload.as_mut() {
                u.busy = false;
                u.error = Some(EXISTS.into());
                u.pending = Some(Pending {
                    text,
                    id,
                    replace_first: true,
                });
            }
            return;
        }
        let body = text.clone();
        let list_server = server.clone();
        self.spawn_net(
            cx,
            async move {
                let msg = server.upload_template(body, opts.overwrite).await?;
                Ok::<_, String>((msg, list_server.list_templates().await))
            },
            move |this, res, cx| {
                let current = this.x.upload.as_ref().is_some_and(|u| u.seq == seq);
                match res {
                    Ok((msg, list)) => {
                        let msg = if opts.replace_confirmed {
                            msg.replacen("Template uploaded", "Template overwritten", 1)
                        } else {
                            msg
                        };
                        if let Ok(rows) = list {
                            this.refresh_templates_keeping(rows, cx);
                        }
                        if current {
                            if let Some(u) = this.x.upload.as_mut() {
                                u.busy = false;
                                u.status = Some(msg.clone().into());
                            }
                        }
                        this.notify_ok(msg);
                    }
                    Err(e) if current => this.upload_error(text, id, opts, ty, e, cx),
                    Err(_) => {}
                }
            },
        );
    }

    /// A failed upload: a 409 on a server that can overwrite becomes a question, anything else an error line.
    fn upload_error(
        &mut self,
        text: String,
        id: Option<String>,
        opts: Opts,
        ty: ServerType,
        e: String,
        cx: &mut Context<Self>,
    ) {
        if opts.overwrite || !e.contains("HTTP 409") {
            self.upload_failed(e);
            return;
        }
        if !supports_overwrite(ty) {
            self.upload_failed(duplicate_without_overwrite_message(ty));
            return;
        }
        if opts.replace_confirmed {
            // Confirmed, and a plain upload was refused: now the vendor overwrite.
            self.upload_text(
                text,
                Opts {
                    overwrite: true,
                    replace_confirmed: false,
                },
                cx,
            );
            return;
        }
        if let Some(u) = self.x.upload.as_mut() {
            u.busy = false;
            u.error = Some(EXISTS.into());
            u.pending = Some(Pending {
                text,
                id,
                replace_first: false,
            });
        }
    }

    fn confirm_overwrite(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.x.upload.as_mut().and_then(|u| u.pending.take()) else {
            return;
        };
        let opts = if p.replace_first {
            Opts {
                overwrite: false,
                replace_confirmed: true,
            }
        } else {
            Opts {
                overwrite: true,
                replace_confirmed: false,
            }
        };
        self.upload_text(p.text, opts, cx);
    }

    /// Replace the template list with a fresh one, keeping the open template (by id) selected and reloading its details.
    fn refresh_templates_keeping(&mut self, rows: Vec<net::TemplateRow>, cx: &mut Context<Self>) {
        let open = self
            .templates
            .get(self.selected_template)
            .map(|t| t.id.clone());
        self.templates = rows
            .into_iter()
            .map(|t| super::Template {
                id: t.id.into(),
                concept: t.concept.into(),
                archetype: t.archetype.into(),
            })
            .collect();
        let at = open
            .and_then(|id| self.templates.iter().position(|t| t.id == id))
            .unwrap_or(0);
        if self.templates.is_empty() {
            self.tree.clear();
        } else {
            self.select_template(at, cx);
        }
    }

    pub fn upload_panel(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let open = self.x.upload.is_some();
        let toggle = btn(
            "tpl-upload-toggle",
            if open { "Close upload" } else { "Upload OPT" },
            open,
            cx.listener(|this, _, window, cx| {
                this.toggle_upload_panel(window, cx);
                cx.notify();
            }),
        );
        let mut col = div()
            .px_4()
            .pb_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().child(toggle));
        let Some(u) = self.x.upload.as_ref() else {
            return col;
        };
        let go = btn(
            "tpl-upload-go",
            if u.busy { "Uploading…" } else { "Upload" },
            true,
            cx.listener(|this, _, _, cx| {
                this.upload_from_path(cx);
                cx.notify();
            }),
        );
        let choose = btn(
            "tpl-upload-choose",
            "Choose file…",
            false,
            cx.listener(|this, _, _, cx| {
                this.choose_opt_file(cx);
            }),
        );
        col = col
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.upload_key(ev, window, cx)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Self::input_box(
                        &u.path,
                        ElementId::from("tpl-upload-path"),
                        window,
                    )))
                    .child(choose)
                    .child(go),
            );
        if let Some(p) = &u.pending {
            let name = p.id.clone().unwrap_or_else(|| "this template".into());
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(TEXT))
                            .child(format!(
                                "Replace the existing template “{name}” on {}?",
                                self.server_label()
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(btn(
                                "tpl-upload-replace",
                                "Replace",
                                true,
                                cx.listener(|this, _, _, cx| {
                                    this.confirm_overwrite(cx);
                                    cx.notify();
                                }),
                            ))
                            .child(btn(
                                "tpl-upload-keep",
                                "Cancel",
                                false,
                                cx.listener(|this, _, _, cx| {
                                    if let Some(u) = this.x.upload.as_mut() {
                                        u.pending = None;
                                        u.error = None;
                                    }
                                    cx.notify();
                                }),
                            )),
                    ),
            );
        }
        col.children(
            u.error
                .clone()
                .map(|e| div().text_size(px(12.)).text_color(rgb(0xff7b7b)).child(e)),
        )
        .children(u.status.clone().map(|s| {
            div()
                .text_size(px(12.))
                .text_color(rgb(super::SUCCESS))
                .child(s)
        }))
        .child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(
            "Enter uploads · Esc closes. An existing template is only replaced after you confirm.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_template_id() {
        let xml = r#"<?xml version="1.0"?><template xmlns="http://schemas.openehr.org/v1"><language><code_string>en</code_string></language><template_id><value>vital_signs.v1</value></template_id><concept>x</concept></template>"#;
        assert_eq!(template_id(xml).as_deref(), Some("vital_signs.v1"));
    }

    #[test]
    fn tolerates_prefixes_entities_and_cdata() {
        assert_eq!(template_id("<o:template><o:template_id><o:value> A &amp; B </o:value></o:template_id></o:template>").as_deref(), Some("A & B"));
        assert_eq!(
            template_id("<t><template_id><value><![CDATA[IDCR <1>]]></value></template_id></t>")
                .as_deref(),
            Some("IDCR <1>")
        );
    }

    #[test]
    fn ignores_values_outside_the_template_id() {
        assert_eq!(template_id("<t><value>nope</value></t>"), None);
        assert_eq!(
            template_id("<t><template_id><value>  </value></template_id></t>"),
            None
        );
        assert_eq!(template_id("<template></template>"), None);
    }

    #[test]
    fn only_ehrbase_overwrites_and_only_it_and_generic_are_asked() {
        assert!(supports_overwrite(ServerType::Ehrbase));
        assert!(!supports_overwrite(ServerType::Generic));
        assert!(duplicate_may_replace(ServerType::Ehrbase));
        assert!(duplicate_may_replace(ServerType::Generic));
        assert!(!duplicate_may_replace(ServerType::FerroEhr));
        assert!(!duplicate_may_replace(ServerType::BetterPlatform));
    }

    #[test]
    fn duplicate_messages_are_server_specific() {
        assert!(duplicate_without_overwrite_message(ServerType::FerroEhr).contains("immutable"));
        assert!(
            duplicate_without_overwrite_message(ServerType::BetterPlatform)
                .contains("new active version")
        );
        assert!(duplicate_without_overwrite_message(ServerType::Generic)
            .contains("remove the existing template"));
    }

    #[test]
    fn overwrite_errors_explain_the_admin_api_statuses() {
        assert!(overwrite_error(403, "x").contains("admin role"));
        assert!(overwrite_error(401, "x").contains("credentials"));
        assert!(overwrite_error(404, "x").contains("Admin API is not enabled"));
        assert!(overwrite_error(422, "x").contains("used by at least one composition"));
        assert!(overwrite_error(404, r#"{"d":"y"}"#).contains(r#"Server said: {"d":"y"}"#));
        assert!(!overwrite_error(403, "  ").contains("Server said"));
        assert_eq!(
            overwrite_error(500, "boom"),
            "Overwrite failed (HTTP 500): boom"
        );
    }
}
