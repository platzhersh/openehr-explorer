//! Editing an EHR's EHR_STATUS (the Tauri `update_ehr_status`): flip `is_queryable` / `is_modifiable` and change the subject.
//! The pure body builder is unit-tested; the rest is GPUI glue (a form in the detail pane, like "Create EHR").

use super::{
    btn, div, is_inspector_shortcut, net, px, rgb, Context, Div, ElementId, Explorer, Field,
    FontWeight, InteractiveElement, KeyDownEvent, ParentElement, SharedString, Styled, Window,
    MUTED, PRIMARY,
};
use serde_json::{json, Value};

/// The edit form of the open EHR's status.
pub struct StatusForm {
    /// Identifies this form instance, so a late response for an earlier (cancelled) form is ignored.
    pub id: u64,
    /// 0 = subject namespace, 1 = subject id.
    pub fields: Vec<Field>,
    pub queryable: bool,
    pub modifiable: bool,
    pub busy: bool,
    pub error: Option<SharedString>,
}

/// `uid.value` of an EHR_STATUS: sent as `If-Match` so a concurrent change is rejected instead of overwritten.
pub fn version_uid(status: &Value) -> Option<&str> {
    status.get("uid")?.get("value")?.as_str()
}

/// The status to PUT: `current` with the flags set and the subject changed. Unchanged subjects are left untouched (so `type`
/// and other server-side details survive); a changed one is patched in place, or created as a PARTY_SELF when there was none.
/// A subject needs both namespace and id (or neither, which keeps the current one).
pub fn updated_status(
    current: &Value,
    queryable: bool,
    modifiable: bool,
    namespace: &str,
    id: &str,
) -> Result<Value, String> {
    let (namespace, id) = (namespace.trim(), id.trim());
    if namespace.is_empty() != id.is_empty() {
        return Err("A subject needs both a namespace and an id (or neither).".into());
    }
    let mut out = current.clone();
    out["is_queryable"] = json!(queryable);
    out["is_modifiable"] = json!(modifiable);
    if id.is_empty() {
        return Ok(out);
    }
    let before = net::parse_ehr_status(current);
    if before.subject_id.as_deref() == Some(id)
        && before.subject_namespace.as_deref() == Some(namespace)
    {
        return Ok(out);
    }
    let has_ref = out.pointer("/subject/external_ref/id").is_some();
    if has_ref {
        out["subject"]["external_ref"]["id"]["value"] = json!(id);
        out["subject"]["external_ref"]["namespace"] = json!(namespace);
    } else {
        out["subject"] = json!({ "_type": "PARTY_SELF", "external_ref": { "_type": "PARTY_REF", "namespace": namespace, "type": "PERSON", "id": { "_type": "GENERIC_ID", "value": id, "scheme": namespace } } });
    }
    Ok(out)
}

impl Explorer {
    pub fn open_status_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.x.status.clone() else {
            return;
        };
        let fields = vec![
            Field::new(
                cx,
                s.subject_namespace.as_deref().unwrap_or(""),
                false,
                "e.g. hospital-mrn",
            ),
            Field::new(
                cx,
                s.subject_id.as_deref().unwrap_or(""),
                false,
                "e.g. P-10234",
            ),
        ];
        fields[0].focus.focus(window);
        self.x.form_seq += 1;
        self.x.status_form = Some(StatusForm {
            id: self.x.form_seq,
            fields,
            queryable: s.is_queryable.unwrap_or(true),
            modifiable: s.is_modifiable.unwrap_or(true),
            busy: false,
            error: None,
        });
    }

    fn status_form_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
                self.submit_status_form(cx);
                cx.notify();
                return;
            }
            "escape" => {
                self.x.status_form = None;
                cx.notify();
                return;
            }
            _ => {}
        }
        let paste = Self::paste_for(ks, cx);
        let Some(form) = self.x.status_form.as_mut() else {
            return;
        };
        if let Some(f) = form.fields.iter_mut().find(|f| f.focus.is_focused(window)) {
            f.handle_key(ks, paste);
            form.error = None;
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn submit_status_form(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.selected_ehr_ref().cloned() else {
            return;
        };
        let Some(form) = self.x.status_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let (ns, id) = (
            form.fields[0].text.trim().to_string(),
            form.fields[1].text.trim().to_string(),
        );
        let (queryable, modifiable, form_id) = (form.queryable, form.modifiable, form.id);
        let ehr_id = e.id.to_string();
        let Some(server) = self.server.clone() else {
            let current = Self::demo_status(&e, 2);
            match updated_status(&current, queryable, modifiable, &ns, &id) {
                Ok(v) => self.status_saved(&ehr_id, &v),
                Err(m) => form.error = Some(m.into()),
            }
            return;
        };
        form.busy = true;
        form.error = None;
        let ehr_req = self.ehr_req;
        self.spawn_net(
            cx,
            async move {
                server
                    .update_ehr_status(&ehr_id, queryable, modifiable, &ns, &id)
                    .await
            },
            move |this, res, _cx| match res {
                Ok((ehr, v)) if this.ehr_req == ehr_req => this.status_saved(&ehr, &v),
                // The selection moved on: nothing on screen belongs to this save any more.
                Ok((ehr, _)) => this.notify_ok(format!("EHR status of {ehr} updated")),
                Err(m) => {
                    if let Some(f) = this.x.status_form.as_mut().filter(|f| f.id == form_id) {
                        f.busy = false;
                        f.error = Some(m.into());
                    }
                }
            },
        );
    }

    /// Show the saved status, close the form and keep the list row's subject in step.
    fn status_saved(&mut self, ehr_id: &str, v: &Value) {
        self.x.status_form = None;
        self.set_status(v);
        self.x.status_hist.clear();
        let subject = net::parse_ehr_status(v).subject_id;
        if let Some(row) = self.ehrs.iter_mut().find(|r| r.id.as_ref() == ehr_id) {
            if subject.is_some() {
                row.subject = subject.map(Into::into);
            }
        }
        self.notify_ok(format!("EHR status of {ehr_id} updated"));
    }

    pub fn status_form_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(form) = self.x.status_form.as_ref() else {
            return div();
        };
        let labels = ["Subject namespace", "Subject id"];
        let mut col =
            div()
                .flex_1()
                .p_6()
                .flex()
                .flex_col()
                .gap_3()
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    this.status_form_key(ev, window, cx)
                }));
        col = col.child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(PRIMARY))
                .child("Edit EHR status"),
        );
        if let Some(e) = self.selected_ehr_ref() {
            col = col.child(
                div()
                    .text_size(px(12.))
                    .font_family(super::MONO)
                    .text_color(rgb(MUTED))
                    .child(format!("EHR {}", e.id)),
            );
        }
        for (i, f) in form.fields.iter().enumerate() {
            col = col.child(Self::labelled(
                labels[i],
                div().w(px(420.)).child(Self::input_box(
                    f,
                    ElementId::from(("status-field", i)),
                    window,
                )),
            ));
        }
        let (q, m) = (form.queryable, form.modifiable);
        col.child(Self::x_toggle("status-queryable", "Queryable", q, |this, v| {
            if let Some(f) = this.x.status_form.as_mut() {
                f.queryable = v;
            }
        }, cx))
        .child(Self::x_toggle("status-modifiable", "Modifiable", m, |this, v| {
            if let Some(f) = this.x.status_form.as_mut() {
                f.modifiable = v;
            }
        }, cx))
        .children(form.error.clone().map(|e| div().text_size(px(13.)).text_color(rgb(0xff7b7b)).child(e)))
        .child(
            div().flex().gap_2()
                .child(btn("status-save", if form.busy { "Saving…" } else { "Save" }, true, cx.listener(|this, _, _, cx| {
                    this.submit_status_form(cx);
                    cx.notify();
                })))
                .child(btn("status-cancel", "Cancel", false, cx.listener(|this, _, _, cx| {
                    this.x.status_form = None;
                    cx.notify();
                }))),
        )
        .child(Self::help("Tab moves between fields · Enter saves · Esc cancels. A subject needs both namespace and id. The change is sent with If-Match, so a concurrent edit by someone else is rejected rather than overwritten."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> Value {
        json!({ "_type": "EHR_STATUS", "uid": { "value": "e::s::1" }, "is_queryable": true, "is_modifiable": true,
            "subject": { "external_ref": { "id": { "_type": "HIER_OBJECT_ID", "value": "P1" }, "namespace": "ns", "type": "PERSON" } } })
    }

    #[test]
    fn reads_the_if_match_uid() {
        assert_eq!(version_uid(&status()), Some("e::s::1"));
        assert_eq!(version_uid(&json!({})), None);
    }

    #[test]
    fn sets_the_flags_and_keeps_an_unchanged_subject() {
        let v = updated_status(&status(), false, true, "ns", "P1").unwrap();
        assert_eq!(v["is_queryable"], json!(false));
        assert_eq!(v["is_modifiable"], json!(true));
        assert_eq!(v["subject"], status()["subject"]);
    }

    #[test]
    fn empty_subject_fields_keep_the_current_subject() {
        let v = updated_status(&status(), true, false, " ", "").unwrap();
        assert_eq!(v["subject"], status()["subject"]);
        assert_eq!(v["is_modifiable"], json!(false));
    }

    #[test]
    fn a_changed_subject_is_patched_in_place() {
        let v = updated_status(&status(), true, true, " ns2 ", " P2 ").unwrap();
        assert_eq!(v["subject"]["external_ref"]["id"]["value"], json!("P2"));
        assert_eq!(
            v["subject"]["external_ref"]["id"]["_type"],
            json!("HIER_OBJECT_ID")
        );
        assert_eq!(v["subject"]["external_ref"]["namespace"], json!("ns2"));
        assert_eq!(v["subject"]["external_ref"]["type"], json!("PERSON"));
    }

    #[test]
    fn a_missing_subject_becomes_a_party_self() {
        let v =
            updated_status(&json!({ "uid": { "value": "u" } }), true, true, "ns", "P9").unwrap();
        assert_eq!(v["subject"]["_type"], json!("PARTY_SELF"));
        assert_eq!(v["subject"]["external_ref"]["id"]["value"], json!("P9"));
        assert_eq!(v["subject"]["external_ref"]["namespace"], json!("ns"));
    }

    #[test]
    fn half_a_subject_is_rejected() {
        assert!(updated_status(&status(), true, true, "ns", "").is_err());
        assert!(updated_status(&status(), true, true, "", "P1").is_err());
    }
}
