//! Pure helpers for creating and editing a composition in FLAT format (a port of the request rules of the Tauri
//! `create_composition` / `update_composition`). No form generation: the FLAT document itself is what gets edited.

use crate::profiles::ServerType;
use serde_json::Value;

/// FLAT media type of commits (the same mapping as the composition GET).
pub fn flat_content_type(t: ServerType) -> &'static str {
    match t {
        ServerType::FerroEhr | ServerType::BetterPlatform => "application/openehr.wt.flat+json",
        ServerType::Ehrbase | ServerType::Generic => "application/openehr.wt.flat.schema+json",
    }
}

/// Header that names the template of a FLAT commit (Better only knows the underscore spelling).
pub fn template_id_header(t: ServerType) -> &'static str {
    match t {
        ServerType::BetterPlatform => "openEHR-TEMPLATE_ID",
        _ => "openehr-template-id",
    }
}

/// The PUT path takes the plain VERSIONED_OBJECT uid, while `If-Match` needs the full version uid.
pub fn versioned_object_uid(uid: &str) -> &str {
    uid.split("::").next().unwrap_or(uid)
}

/// What the user typed has to be a JSON object (a FLAT composition is a flat key/value map).
pub fn parse_flat(text: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Not valid JSON: {e}"))?;
    if v.is_object() {
        Ok(v)
    } else {
        Err("A FLAT composition must be a JSON object".to_string())
    }
}

/// The uid a commit answered with: the last path segment of `Location`, else `uid.value` of the body.
pub fn committed_uid(location: Option<&str>, body: &str) -> Result<String, String> {
    if let Some(l) = location.filter(|l| !l.trim().is_empty()) {
        let last = l.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        if !last.is_empty() {
            return Ok(last.to_string());
        }
        return Err("Could not extract composition UID from Location header".to_string());
    }
    if body.trim().is_empty() {
        return Err("No Location header or response body found".to_string());
    }
    let v: Value =
        serde_json::from_str(body).map_err(|e| format!("Failed to parse response: {e}"))?;
    v.pointer("/uid/value")
        .and_then(Value::as_str)
        .map(String::from)
        .ok_or_else(|| "Composition UID not found in response".to_string())
}

/// Pretty-printed text for the editor.
pub fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_type_and_header_follow_the_server_type() {
        assert_eq!(
            flat_content_type(ServerType::Ehrbase),
            "application/openehr.wt.flat.schema+json"
        );
        assert_eq!(
            flat_content_type(ServerType::BetterPlatform),
            "application/openehr.wt.flat+json"
        );
        assert_eq!(
            flat_content_type(ServerType::FerroEhr),
            "application/openehr.wt.flat+json"
        );
        assert_eq!(
            template_id_header(ServerType::BetterPlatform),
            "openEHR-TEMPLATE_ID"
        );
        assert_eq!(
            template_id_header(ServerType::Ehrbase),
            "openehr-template-id"
        );
    }

    #[test]
    fn the_put_path_drops_the_version_suffix() {
        assert_eq!(versioned_object_uid("abc::sys.example::2"), "abc");
        assert_eq!(versioned_object_uid("abc"), "abc");
    }

    #[test]
    fn only_json_objects_are_flat_compositions() {
        assert!(parse_flat(r#"{"ctx/language":"en"}"#).is_ok());
        assert!(parse_flat("[1]").unwrap_err().contains("object"));
        assert!(parse_flat("{oops")
            .unwrap_err()
            .starts_with("Not valid JSON"));
    }

    #[test]
    fn the_new_uid_comes_from_location_then_body() {
        assert_eq!(
            committed_uid(
                Some("http://h/rest/openehr/v1/ehr/e/composition/u1::s::1"),
                ""
            )
            .unwrap(),
            "u1::s::1"
        );
        assert_eq!(
            committed_uid(None, r#"{"uid":{"value":"u2::s::1"}}"#).unwrap(),
            "u2::s::1"
        );
        assert!(committed_uid(None, "").unwrap_err().contains("No Location"));
        assert!(committed_uid(None, "{}").unwrap_err().contains("not found"));
        assert!(committed_uid(Some("http://h/x/"), "").is_ok());
    }
}
