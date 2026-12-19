//! Server-side STORED_QUERY definitions (`GET /definition/query`, `POST /query/{name}[/{version}]`), ported from the Tauri
//! `list_stored_queries` / `get_stored_query_definition` / `execute_stored_query` and the `$param` detection of `AqlRunner.vue`.
//! Pure so it can be unit-tested; the HTTP calls are in `net.rs`.

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub name: String,
    pub version: Option<String>,
    pub kind: Option<String>,
    pub saved_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub name: String,
    pub version: Option<String>,
    pub kind: Option<String>,
    pub q: Option<String>,
    pub saved_time: Option<String>,
}

fn query_name(item: &Value, fallback: &str) -> String {
    ["query_name", "name", "qualified_query_name"]
        .iter()
        .find_map(|k| item.get(k).and_then(Value::as_str))
        .unwrap_or(fallback)
        .to_string()
}

fn text(item: &Value, key: &str) -> Option<String> {
    item.get(key).and_then(Value::as_str).map(String::from)
}

/// A bare array or `{ "queries": [...] }`.
pub fn parse_list(body: &Value) -> Vec<Summary> {
    let items = body
        .as_array()
        .or_else(|| body.get("queries").and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();
    items
        .iter()
        .map(|i| Summary {
            name: query_name(i, "?"),
            version: text(i, "version"),
            kind: text(i, "type"),
            saved_time: text(i, "saved_time"),
        })
        .collect()
}

/// A single object, or a list of versions (the first, usually the latest, wins).
pub fn parse_definition(
    body: &Value,
    fallback_name: &str,
    requested_version: Option<&str>,
) -> Definition {
    let item = match body {
        Value::Array(a) => a.first().cloned().unwrap_or(Value::Null),
        other => other.clone(),
    };
    Definition {
        name: query_name(&item, fallback_name),
        version: text(&item, "version").or_else(|| requested_version.map(String::from)),
        kind: text(&item, "type"),
        q: text(&item, "q"),
        saved_time: text(&item, "saved_time"),
    }
}

/// `$name` parameters of the AQL text, each once, in order of first use (`/\$([a-zA-Z_]\w*)/g`).
pub fn param_names(q: &str) -> Vec<String> {
    let chars: Vec<char> = q.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$'
            && chars
                .get(i + 1)
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == '_')
        {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            let name: String = chars[i + 1..j].iter().collect();
            if !out.contains(&name) {
                out.push(name);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// The `query_parameters` request body: only parameters with a non-blank value are sent.
pub fn request_body(params: &[(String, String)]) -> Value {
    let map: serde_json::Map<String, Value> = params
        .iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, v)| (k.clone(), json!(v)))
        .collect();
    json!({ "query_parameters": map })
}

/// `{base}/{name}[/{version}]` with both parts percent-encoded by `enc`; an empty version is omitted.
pub fn url_with(
    base: &str,
    name: &str,
    version: Option<&str>,
    enc: impl Fn(&str) -> String,
) -> String {
    let mut url = format!("{}/{}", base, enc(name));
    if let Some(v) = version.filter(|v| !v.is_empty()) {
        url.push('/');
        url.push_str(&enc(v));
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_accepts_an_array_or_a_queries_envelope() {
        let a = json!([{ "name": "org.example::bp", "version": "1.0.0", "type": "aql", "saved_time": "2026-01-01T00:00:00Z" }, { "qualified_query_name": "x" }]);
        let s = parse_list(&a);
        assert_eq!(
            s[0],
            Summary {
                name: "org.example::bp".into(),
                version: Some("1.0.0".into()),
                kind: Some("aql".into()),
                saved_time: Some("2026-01-01T00:00:00Z".into())
            }
        );
        assert_eq!((s[1].name.as_str(), s[1].version.as_deref()), ("x", None));
        assert_eq!(
            parse_list(&json!({ "queries": [{ "query_name": "q" }] }))[0].name,
            "q"
        );
        assert!(parse_list(&json!("nope")).is_empty());
    }

    #[test]
    fn definition_takes_the_first_of_a_version_list_and_keeps_the_requested_version() {
        let d = parse_definition(
            &json!([{ "name": "n", "q": "SELECT 1", "version": "2.0.0" }, { "name": "n", "version": "1.0.0" }]),
            "fb",
            None,
        );
        assert_eq!(
            (d.name.as_str(), d.version.as_deref(), d.q.as_deref()),
            ("n", Some("2.0.0"), Some("SELECT 1"))
        );
        let d = parse_definition(&json!({ "q": "SELECT 2" }), "fb", Some("3"));
        assert_eq!((d.name.as_str(), d.version.as_deref()), ("fb", Some("3")));
        assert_eq!(parse_definition(&json!([]), "fb", None).q, None);
    }

    #[test]
    fn parameter_names_are_unique_and_ordered() {
        assert_eq!(param_names("SELECT e FROM EHR e WHERE e/ehr_id/value = $ehr_id AND x > $min OR y = $ehr_id AND $_u AND cost = '$5' AND $1a"), vec!["ehr_id", "min", "_u"]);
        assert!(param_names("SELECT 1").is_empty());
        assert!(param_names("a $ b $").is_empty());
    }

    #[test]
    fn blank_parameters_are_not_sent() {
        let b = request_body(&[
            ("a".into(), "1".into()),
            ("b".into(), "  ".into()),
            ("c".into(), String::new()),
        ]);
        assert_eq!(b, json!({ "query_parameters": { "a": "1" } }));
        assert_eq!(request_body(&[]), json!({ "query_parameters": {} }));
    }

    #[test]
    fn urls_encode_name_and_optional_version() {
        let enc = |s: &str| s.replace(':', "%3A").replace(' ', "%20");
        assert_eq!(
            url_with("http://h/definition/query", "org::q 1", Some("1.0"), enc),
            "http://h/definition/query/org%3A%3Aq%201/1.0"
        );
        assert_eq!(
            url_with("http://h/query", "q", Some(""), enc),
            "http://h/query/q"
        );
        assert_eq!(
            url_with("http://h/query", "q", None, enc),
            "http://h/query/q"
        );
    }
}
