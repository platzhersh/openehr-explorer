//! `openehr://` resource URIs for the MCP server (OEH-189, phase 3).
//!
//! ```text
//! openehr://<server>/templates/<template_id>
//! openehr://<server>/ehrs/<ehr_id>/compositions/<composition_uid>
//! ```
//! `<server>` is a profile name or id; every segment is percent-encoded.

#[derive(Debug, Clone, PartialEq)]
pub enum ResourceRef {
    /// The Web Template of a template.
    Template { server: String, template_id: String },
    /// A composition in canonical JSON.
    Composition {
        server: String,
        ehr_id: String,
        composition_uid: String,
    },
}

pub const TEMPLATE_URI_TEMPLATE: &str = "openehr://{server}/templates/{template_id}";
pub const COMPOSITION_URI_TEMPLATE: &str =
    "openehr://{server}/ehrs/{ehr_id}/compositions/{composition_uid}";

fn decode(segment: &str) -> Option<String> {
    let s = urlencoding::decode(segment).ok()?.into_owned();
    (!s.is_empty()).then_some(s)
}

pub fn parse(uri: &str) -> Option<ResourceRef> {
    let rest = uri.strip_prefix("openehr://")?;
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [server, "templates", template_id] => Some(ResourceRef::Template {
            server: decode(server)?,
            template_id: decode(template_id)?,
        }),
        [server, "ehrs", ehr_id, "compositions", uid] => Some(ResourceRef::Composition {
            server: decode(server)?,
            ehr_id: decode(ehr_id)?,
            composition_uid: decode(uid)?,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_template_and_composition() {
        assert_eq!(
            parse("openehr://Stub%20CDR/templates/vital_signs.v1"),
            Some(ResourceRef::Template {
                server: "Stub CDR".into(),
                template_id: "vital_signs.v1".into()
            })
        );
        assert_eq!(
            parse("openehr://p1/ehrs/e-1/compositions/a%3A%3Ab%3A%3A1"),
            Some(ResourceRef::Composition {
                server: "p1".into(),
                ehr_id: "e-1".into(),
                composition_uid: "a::b::1".into()
            })
        );
    }

    #[test]
    fn rejects_other_shapes() {
        for uri in [
            "aql://cheatsheet",
            "openehr://p1",
            "openehr://p1/templates",
            "openehr://p1/templates/",
            "openehr://p1/templates/a/b",
            "openehr://p1/ehrs/e/compositions",
            "openehr:///templates/x",
        ] {
            assert_eq!(parse(uri), None, "{uri}");
        }
    }
}
