//! Pure AQL helpers for the MCP tools (OEH-189, phase 2): a local lint, AQL
//! path extraction from a Web Template, and the cheat-sheet text. Nothing here
//! talks to a CDR.

use serde::Serialize;
use serde_json::Value;

// ---------------------------------------------------------------------------
// Lint
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct AqlLint {
    /// False when the query is certain to be rejected or is not read-only.
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Blank the inside of quoted strings and all comments (`-- …` to the end of
/// the line, `/* … */`), so keywords, quotes and brackets there are ignored.
/// Line breaks are kept. Errors on an unterminated string.
fn mask_strings(query: &str) -> Result<String, String> {
    let chars: Vec<char> = query.chars().collect();
    let mut out = String::with_capacity(query.len());
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(q) => {
                if escaped {
                    escaped = false;
                    out.push(' ');
                } else if c == '\\' {
                    escaped = true;
                    out.push(' ');
                } else if c == q {
                    quote = None;
                    out.push(c);
                } else {
                    out.push(' ');
                }
            }
            None => {
                if c == '\'' || c == '"' {
                    quote = Some(c);
                    out.push(c);
                } else if c == '-' && chars.get(i + 1) == Some(&'-') {
                    while i < chars.len() && chars[i] != '\n' {
                        out.push(' ');
                        i += 1;
                    }
                    continue;
                } else if c == '/' && chars.get(i + 1) == Some(&'*') {
                    out.push_str("  ");
                    i += 2;
                    while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                        out.push(if chars[i] == '\n' { '\n' } else { ' ' });
                        i += 1;
                    }
                    if i < chars.len() {
                        out.push_str("  ");
                        i += 2;
                    }
                    continue;
                } else {
                    out.push(c);
                }
            }
        }
        i += 1;
    }
    match quote {
        Some(q) => Err(format!("Unterminated string literal (missing closing {q})")),
        None => Ok(out),
    }
}

/// Whitespace runs collapsed to one space, so phrases like `ORDER BY` match.
fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Byte offset of `word` as a whole word in `hay` (both already upper-case).
fn find_word(hay: &str, word: &str, from: usize) -> Option<usize> {
    let mut start = from;
    while let Some(rel) = hay.get(start..)?.find(word) {
        let at = start + rel;
        let before_ok = hay[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !is_word_char(c));
        let after_ok = hay[at + word.len()..]
            .chars()
            .next()
            .is_none_or(|c| !is_word_char(c));
        if before_ok && after_ok {
            return Some(at);
        }
        start = at + word.len();
    }
    None
}

/// Replace everything inside `[...]` with spaces.
fn blank_predicates(s: &str) -> String {
    let mut depth = 0usize;
    s.chars()
        .map(|c| match c {
            '[' => {
                depth += 1;
                c
            }
            ']' => {
                depth = depth.saturating_sub(1);
                c
            }
            _ if depth > 0 => ' ',
            _ => c,
        })
        .collect()
}

/// `kw` as a whole word that is not an alias (`... AS UPDATE`).
fn find_write_keyword(hay: &str, kw: &str) -> bool {
    let mut from = 0;
    while let Some(at) = find_word(hay, kw, from) {
        if !hay[..at].trim_end().ends_with(" AS") {
            return true;
        }
        from = at + kw.len();
    }
    false
}

const WRITE_KEYWORDS: [&str; 7] = [
    "INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "CREATE", "TRUNCATE",
];

/// First path-like token starting with `<alias>/` inside `segment`.
fn mentions_alias_path(segment: &str, alias: &str) -> bool {
    let prefix = format!("{alias}/");
    segment
        .split_whitespace()
        .any(|t| t.trim_start_matches(['(', ',']).starts_with(&prefix))
}

/// Net count of `open`/`close` in `masked` (string contents already blanked).
fn bracket_balance(masked: &str, open: char, close: char) -> i32 {
    masked.chars().fold(0, |n, c| {
        if c == open {
            n + 1
        } else if c == close {
            n - 1
        } else {
            n
        }
    })
}

/// Errors that make the query certain to fail or not a read. `masked` has
/// string contents blanked; `up` is the whitespace-collapsed upper-case form.
fn structural_errors(masked: &str, up: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if masked.trim_end_matches(';').contains(';') {
        errors.push("Only one statement is allowed; remove the extra ';'.".to_string());
    }
    if !up.starts_with("SELECT ") {
        errors.push("An AQL query must start with SELECT.".to_string());
    }
    // Archetype ids in `[...]` and aliases after `AS` are identifiers, not statements.
    let checked = blank_predicates(up);
    for kw in WRITE_KEYWORDS {
        if find_write_keyword(&checked, kw) {
            errors.push(format!(
                "'{kw}' is not allowed: AQL is read-only and this server only runs reads."
            ));
        }
    }
    if find_word(up, "FROM", 0).is_none() {
        errors.push(
            "Missing FROM clause (for example FROM EHR e CONTAINS COMPOSITION c).".to_string(),
        );
    }
    if up.starts_with("SELECT *") || up.starts_with("SELECT DISTINCT *") {
        errors.push(
            "AQL has no 'SELECT *'. Select explicit paths, e.g. SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c."
                .to_string(),
        );
    }
    if bracket_balance(masked, '(', ')') != 0 {
        errors.push("Unbalanced parentheses.".to_string());
    }
    if bracket_balance(masked, '[', ']') != 0 {
        errors.push("Unbalanced square brackets (archetype or node predicates).".to_string());
    }
    errors
}

/// Alias bound to the EHR in `FROM EHR <alias>`, if there is one.
fn ehr_alias(norm: &str, from_at: usize) -> Option<String> {
    const CLAUSE_WORDS: [&str; 5] = ["CONTAINS", "WHERE", "ORDER", "LIMIT", "OFFSET"];
    norm[from_at..]
        .split_whitespace()
        .skip_while(|t| !t.eq_ignore_ascii_case("EHR"))
        .nth(1)
        .filter(|a| !CLAUSE_WORDS.contains(&a.to_ascii_uppercase().as_str()))
        .map(str::to_string)
}

/// Offset of the first of `stops` found after `from`, or the end of `up`.
fn clause_end(up: &str, from: usize, stops: &[&str]) -> usize {
    stops
        .iter()
        .filter_map(|s| find_word(up, s, from))
        .min()
        .unwrap_or(up.len())
}

/// ADR-0027: EHR-level attributes in WHERE / ORDER BY are unreliable on EHRBase.
fn ehr_level_warnings(norm: &str, up: &str, from_at: usize) -> Vec<String> {
    let mut warnings = Vec::new();
    let Some(alias) = ehr_alias(norm, from_at) else {
        return warnings;
    };
    if let Some(w) = find_word(up, "WHERE", from_at) {
        let end = clause_end(up, w + 5, &["ORDER", "LIMIT", "OFFSET"]);
        let (seg, seg_up) = (&norm[w..end], &up[w..end]);
        let risky = seg_up.contains(" LIKE ") || seg.contains(&format!("{alias}/time_created"));
        if risky && mentions_alias_path(seg, &alias) {
            warnings.push(format!(
                "WHERE on EHR-level '{alias}/…' with LIKE or time_created is unreliable on EHRBase (error, or silently empty). Equality on {alias}/ehr_id/value is fine. See aql://cheatsheet."
            ));
        }
    }
    if let Some(o) = find_word(up, "ORDER", from_at) {
        let seg = &norm[o..clause_end(up, o + 5, &["LIMIT", "OFFSET"])];
        if mentions_alias_path(seg, &alias) {
            warnings.push(format!(
                "ORDER BY on EHR-level '{alias}/…' is rejected by EHRBase. Order by a composition path instead."
            ));
        }
    }
    warnings
}

/// The query to send: when it has no `LIMIT`, one of `rows + 1` is appended so
/// the CDR never returns an unbounded result (the extra row lets the caller
/// tell that rows were cut). Returns the query and whether a limit was added.
/// Expects a query that already passed `lint_aql`.
pub fn bounded_query(query: &str, rows: usize) -> (String, bool) {
    let trimmed = query.trim().trim_end_matches(';').trim_end();
    // Look for the clause outside strings, `--` comments and `[...]` predicates
    // (an archetype id can contain the word "limit"). The deprecated `TOP n`
    // is a bound too, and AQL forbids combining it with LIMIT.
    let bounded = mask_strings(trimmed)
        .map(|m| {
            let up = blank_predicates(&collapse_ws(&m).to_uppercase());
            find_word(&up, "LIMIT", 0).is_some() || find_word(&up, "TOP", 0).is_some()
        })
        .unwrap_or(true);
    if bounded {
        (trimmed.to_string(), false)
    } else {
        // A newline keeps a trailing `--` comment from swallowing the clause.
        (format!("{trimmed}\nLIMIT {}", rows + 1), true)
    }
}

/// Structural checks that need no CDR. Catches what is certain to fail or is
/// not a read, and warns about patterns known to misbehave (ADR-0027).
pub fn lint_aql(query: &str) -> AqlLint {
    let mut lint = AqlLint::default();
    let trimmed = query.trim();
    if trimmed.is_empty() {
        lint.errors.push("The query is empty.".into());
        return lint;
    }
    let masked = match mask_strings(trimmed) {
        Ok(m) => m,
        Err(e) => {
            lint.errors.push(e);
            return lint;
        }
    };
    let norm = collapse_ws(masked.trim_end_matches(';').trim_end());
    let up = norm.to_ascii_uppercase();

    lint.errors = structural_errors(&masked, &up);
    if !lint.errors.is_empty() {
        return lint;
    }
    lint.valid = true;

    if find_word(&up, "LIMIT", 0).is_none() && find_word(&up, "COUNT", 0).is_none() {
        lint.warnings
            .push("No LIMIT: the CDR may return a very large result. Add e.g. LIMIT 20.".into());
    }
    if let Some(from_at) = find_word(&up, "FROM", 0) {
        lint.warnings
            .extend(ehr_level_warnings(&norm, &up, from_at));
    }
    lint
}

// ---------------------------------------------------------------------------
// Hints for CDR error messages
// ---------------------------------------------------------------------------

/// Plain-language pointer appended to a CDR's AQL error, when it matches a
/// pattern this project has met before.
pub fn error_hint(error: &str) -> Option<&'static str> {
    let e = error.to_ascii_lowercase();
    if e.contains("not implemented") || e.contains("not supported") {
        Some("This CDR does not support part of the query (often WHERE/ORDER BY on an EHR-level attribute such as e/time_created). Rewrite it without that clause. See aql://cheatsheet.")
    } else if e.contains("parse")
        || e.contains("syntax")
        || e.contains("mismatched")
        || e.contains("unexpected")
    {
        Some("The CDR could not parse the query. Check aliases, brackets around archetype/node predicates, and that strings use single quotes. Use validate_aql and get_aql_paths.")
    } else if e.contains("template") && e.contains("not found") {
        Some("Check the template id with list_templates.")
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Web Template → AQL paths
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AqlPathEntry {
    /// `archetype` (a CONTAINS target) or `element` (a value you can SELECT).
    pub kind: &'static str,
    pub name: String,
    pub rm_type: String,
    /// Path from the composition, without alias; add `c` for a COMPOSITION c.
    pub aql_path: String,
    /// Nearest enclosing archetype, for `CONTAINS`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archetype_id: Option<String>,
    /// For elements: the path below that archetype, to prefix with its alias.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_in_archetype: Option<String>,
    /// For elements: attributes to append, e.g. `magnitude` and `units`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub value_attributes: Vec<String>,
    /// For archetypes: the CONTAINS clause that binds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contains_example: Option<String>,
}

/// Key lookup tolerant of EHRBase's camelCase and Better's snake_case.
fn field<'a>(node: &'a Value, camel: &str, snake: &str) -> Option<&'a Value> {
    node.get(camel).or_else(|| node.get(snake))
}

fn str_field(node: &Value, camel: &str, snake: &str) -> Option<String> {
    field(node, camel, snake)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Attributes of a data value type that hold the actual value.
pub fn value_attributes(rm_type: &str) -> Vec<&'static str> {
    match rm_type {
        "DV_QUANTITY" => vec!["magnitude", "units"],
        "DV_COUNT" => vec!["magnitude"],
        "DV_PROPORTION" => vec!["numerator", "denominator"],
        "DV_CODED_TEXT" => vec![
            "value",
            "defining_code/code_string",
            "defining_code/terminology_id/value",
        ],
        "DV_ORDINAL" => vec!["value", "symbol/value", "symbol/defining_code/code_string"],
        "DV_IDENTIFIER" => vec!["id"],
        "DV_TEXT" | "DV_DATE" | "DV_DATE_TIME" | "DV_TIME" | "DV_BOOLEAN" | "DV_DURATION"
        | "DV_URI" | "DV_EHR_URI" => vec!["value"],
        "DV_PARSABLE" => vec!["value", "formalism"],
        "DV_MULTIMEDIA" => vec![
            "alternate_text",
            "uri/value",
            "media_type/code_string",
            "size",
        ],
        // DV_INTERVAL, DV_STATE and other types have no single scalar to select.
        _ => Vec::new(),
    }
}

/// RM class of an archetype id: `openEHR-EHR-OBSERVATION.x.v1` → `OBSERVATION`.
fn archetype_class(archetype_id: &str) -> Option<&str> {
    archetype_id.split('.').next()?.rsplit('-').next()
}

pub struct TemplatePaths {
    pub composition_archetype_id: Option<String>,
    pub entries: Vec<AqlPathEntry>,
}

pub fn extract_aql_paths(web_template: &Value) -> TemplatePaths {
    let mut out = TemplatePaths {
        composition_archetype_id: None,
        entries: Vec::new(),
    };
    if let Some(tree) = web_template.get("tree") {
        out.composition_archetype_id =
            str_field(tree, "nodeId", "node_id").filter(|id| id.starts_with("openEHR-"));
        walk(tree, None, &mut out.entries);
    }
    out
}

/// `current` is the nearest enclosing archetype: (archetype id, its aql path).
fn walk(node: &Value, current: Option<(&str, &str)>, entries: &mut Vec<AqlPathEntry>) {
    let aql_path = str_field(node, "aqlPath", "aql_path");
    let node_id = str_field(node, "nodeId", "node_id");
    let rm_type = str_field(node, "rmType", "rm_type").unwrap_or_default();
    let name = str_field(node, "localizedName", "localized_name")
        .or_else(|| str_field(node, "name", "name"))
        .or_else(|| str_field(node, "id", "id"))
        .unwrap_or_default();

    let archetype_here = node_id.as_deref().filter(|id| id.starts_with("openEHR-"));
    let mut next = current;
    if let (Some(arch), Some(path)) = (archetype_here, aql_path.as_deref()) {
        next = Some((arch, path));
        if let Some(class) = archetype_class(arch) {
            entries.push(AqlPathEntry {
                kind: "archetype",
                name: name.clone(),
                rm_type: rm_type.clone(),
                aql_path: path.to_string(),
                archetype_id: Some(arch.to_string()),
                path_in_archetype: None,
                value_attributes: Vec::new(),
                contains_example: Some(format!("CONTAINS {class} x [{arch}]")),
            });
        }
    } else if rm_type.starts_with("DV_") {
        if let Some(path) = aql_path.as_deref() {
            // Leaf DV nodes address the element's `value`; make that explicit.
            // Element paths end in a node predicate (`items[at0004]`) and need
            // `/value`; context fields such as `/context/start_time` already
            // address the data value.
            let base = if path.ends_with("/value") || !path.ends_with(']') {
                path.to_string()
            } else {
                format!("{path}/value")
            };
            let in_arch = current.and_then(|(_, root)| base.strip_prefix(root).map(str::to_string));
            entries.push(AqlPathEntry {
                kind: "element",
                name: name.clone(),
                rm_type: rm_type.clone(),
                aql_path: base,
                archetype_id: current.map(|(a, _)| a.to_string()),
                path_in_archetype: in_arch,
                value_attributes: value_attributes(&rm_type)
                    .into_iter()
                    .map(String::from)
                    .collect(),
                contains_example: None,
            });
        }
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            walk(child, next, entries);
        }
    }
}

// ---------------------------------------------------------------------------
// Cheat sheet
// ---------------------------------------------------------------------------

pub const CHEATSHEET: &str = r#"# AQL cheat sheet (openEHR Explorer)

## Shape
SELECT <path> [AS name], ...
FROM EHR e [CONTAINS COMPOSITION c [<archetype id>] [CONTAINS OBSERVATION o [<archetype id>]]]
[WHERE <condition>]
[ORDER BY <path> [ASC|DESC]]
[LIMIT n [OFFSET m]]

- Strings use single quotes. There is no `SELECT *`; select explicit paths.
- Path = alias, then RM attributes: `e/ehr_id/value`, `c/uid/value`, `c/name/value`,
  `c/context/start_time/value`, `c/composer/name`, `c/archetype_details/template_id/value`.
- Archetype predicate in CONTAINS: `OBSERVATION o [openEHR-EHR-OBSERVATION.blood_pressure.v2]`.
- Node predicate inside a path: `data[at0001]/events[at0006]/data[at0003]/items[at0004]/value/magnitude`.
- `COUNT(c/uid/value)` counts. In the AQL spec `LIKE` uses `*` (any characters) and `?` (one
  character), not SQL's `%`; some CDRs may also accept `%`, so check on the one you use.

## Filter by template
WHERE c/archetype_details/template_id/value = 'vital_signs.v1'

## Value attributes by data type (append to the element's `.../value`)
DV_QUANTITY: magnitude, units. DV_COUNT: magnitude. DV_TEXT, DV_DATE, DV_DATE_TIME,
DV_TIME, DV_BOOLEAN, DV_DURATION, DV_URI: value. DV_PARSABLE: value, formalism.
DV_MULTIMEDIA: alternate_text, uri/value, media_type/code_string, size. Other types (for example
DV_INTERVAL) have no single scalar: use their parts. DV_CODED_TEXT: value, defining_code/code_string,
defining_code/terminology_id/value. DV_ORDINAL: value, symbol/value. DV_IDENTIFIER: id.
`get_aql_paths` lists these per element.

## Known CDR limits (verified on EHRBase; see ADR-0027)
- `WHERE e/time_created/value ...` is rejected ("Not implemented").
- `ORDER BY e/time_created/value` and `ORDER BY e/ehr_id/value` are rejected.
- `WHERE e/ehr_id/value LIKE 'abc%'` returned HTTP 200 with an EMPTY result even when
  matching EHRs exist (ADR-0027; this was tried with `%`, the `*` form was not retested).
  Treat an empty result as unverified; use equality on the full id.
- Equality on `e/ehr_id/value` works. Paths on contained objects (COMPOSITION, EHR_STATUS)
  work as documented. Other CDRs (Better Platform, FerroEHR) were not checked here: verify.

## Working method
1. list_servers, then list_templates for the CDR.
2. get_aql_paths(template_id, search) for exact paths. Never guess at-codes.
3. validate_aql, then execute_aql with a small LIMIT first.
4. An empty result can mean a wrong template id, a wrong path, or one of the limits above.

## Examples
SELECT c/uid/value, c/context/start_time/value
FROM EHR e CONTAINS COMPOSITION c
WHERE c/archetype_details/template_id/value = 'vital_signs.v1'
ORDER BY c/context/start_time/value DESC LIMIT 20

SELECT e/ehr_id/value, o/data[at0001]/events[at0006]/data[at0003]/items[at0004]/value/magnitude
FROM EHR e CONTAINS COMPOSITION c CONTAINS OBSERVATION o [openEHR-EHR-OBSERVATION.blood_pressure.v2]
LIMIT 20
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ok(q: &str) -> AqlLint {
        let l = lint_aql(q);
        assert!(l.valid, "{q}: {:?}", l.errors);
        l
    }

    fn errs(q: &str) -> Vec<String> {
        let l = lint_aql(q);
        assert!(!l.valid, "{q} should be invalid");
        l.errors
    }

    #[test]
    fn aliases_and_archetype_ids_are_not_write_statements() {
        ok("SELECT c/uid/value AS update FROM EHR e CONTAINS COMPOSITION c LIMIT 1");
        ok("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c CONTAINS ACTION a [openEHR-EHR-ACTION.create.v1] LIMIT 1");
        // Real write statements stay rejected, also next to such identifiers.
        errs("DELETE FROM EHR e");
        errs("SELECT c/uid/value AS x FROM EHR e CONTAINS COMPOSITION c [a.b.v1]; DROP TABLE x");
        errs("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c WHERE 1 = 1 UPDATE x");
    }

    #[test]
    fn context_paths_are_not_given_a_second_value() {
        let wt = json!({"tree": {"id": "t", "rmType": "COMPOSITION", "nodeId": "openEHR-EHR-COMPOSITION.x.v1",
        "aqlPath": "", "children": [
          {"id": "start_time", "rmType": "DV_DATE_TIME", "aqlPath": "/context/start_time"},
          {"id": "setting", "rmType": "DV_CODED_TEXT", "aqlPath": "/context/setting"},
          {"id": "e", "rmType": "DV_TEXT", "aqlPath": "/content[x]/items[at0004]"}
        ]}});
        let p = extract_aql_paths(&wt);
        let path = |n: &str| {
            p.entries
                .iter()
                .find(|e| e.name == n)
                .unwrap()
                .aql_path
                .clone()
        };
        assert_eq!(path("start_time"), "/context/start_time");
        assert_eq!(path("setting"), "/context/setting");
        assert_eq!(path("e"), "/content[x]/items[at0004]/value");
    }

    #[test]
    fn comments_are_ignored_by_the_lint() {
        ok("SELECT e/ehr_id/value FROM EHR e -- patient's ids, UPDATE (\nLIMIT 5");
        ok("SELECT e/ehr_id/value /* DROP [ */ FROM EHR e LIMIT 5");
        // `--` inside a string is data, not a comment.
        ok("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c WHERE c/name/value = 'a--b' LIMIT 5");
        errs("SELECT e/ehr_id/value FROM EHR e -- ok\n; DROP TABLE x");
        // Appended LIMIT keeps the line break after a trailing comment.
        let (q, added) = bounded_query("SELECT e/ehr_id/value FROM EHR e -- patient's ids", 10);
        assert!(added && q.ends_with("\nLIMIT 11"));
    }

    #[test]
    fn types_without_a_scalar_advertise_none() {
        assert_eq!(value_attributes("DV_DATE_TIME"), vec!["value"]);
        assert!(value_attributes("DV_INTERVAL").is_empty());
        assert!(value_attributes("DV_MULTIMEDIA").contains(&"uri/value"));
        assert!(!value_attributes("DV_MULTIMEDIA").contains(&"value"));
    }

    #[test]
    fn unbounded_queries_get_a_limit() {
        let (q, added) = bounded_query("SELECT e/ehr_id/value FROM EHR e;", 100);
        assert_eq!(q, "SELECT e/ehr_id/value FROM EHR e\nLIMIT 101");
        assert!(added);
        let (q, added) = bounded_query("SELECT e/ehr_id/value FROM EHR e limit 5", 100);
        assert_eq!(q, "SELECT e/ehr_id/value FROM EHR e limit 5");
        assert!(!added);
        // A LIMIT inside a string literal does not count.
        let (q, added) = bounded_query(
            "SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c WHERE c/name/value = 'limit'",
            10,
        );
        assert!(added && q.ends_with("LIMIT 11"));
        // The word in an archetype id or a comment is not a LIMIT clause.
        let (q, added) = bounded_query(
            "SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c [openEHR-EHR-COMPOSITION.limit.v1]",
            10,
        );
        assert!(added && q.ends_with("LIMIT 11"));
        // A trailing comment must not swallow the appended clause.
        let (q, added) = bounded_query("SELECT e/ehr_id/value FROM EHR e -- ids", 10);
        assert!(added && q.ends_with("\nLIMIT 11"));
        let (_, added) = bounded_query("SELECT e/ehr_id/value FROM EHR e -- limit 5", 10);
        assert!(added);
        // An existing TOP bound is kept; TOP and LIMIT must not be combined.
        let (q, added) = bounded_query("SELECT TOP 5 e/ehr_id/value FROM EHR e", 10);
        assert!(!added && !q.contains("LIMIT"));
    }

    #[test]
    fn accepts_a_normal_query() {
        let l = ok("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c LIMIT 5");
        assert!(l.warnings.is_empty());
    }

    #[test]
    fn rejects_non_reads_and_non_aql() {
        assert!(errs("DELETE FROM EHR e")[0].contains("must start with SELECT"));
        assert!(errs("SELECT c FROM EHR e; DROP TABLE x")
            .iter()
            .any(|e| e.contains("Only one statement")));
        assert!(errs("SELECT * FROM EHR e")[0].contains("no 'SELECT *'"));
        assert!(errs("SELECT e/ehr_id/value")
            .iter()
            .any(|e| e.contains("Missing FROM")));
        assert!(errs("").len() == 1);
    }

    #[test]
    fn keywords_inside_strings_are_ignored() {
        ok("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c WHERE c/name/value = 'delete from; (x' LIMIT 1");
    }

    #[test]
    fn catches_unbalanced_and_unterminated() {
        assert!(
            errs("SELECT COUNT(c/uid/value FROM EHR e CONTAINS COMPOSITION c")
                .iter()
                .any(|e| e.contains("parentheses"))
        );
        assert!(
            errs("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c [openEHR-EHR-X.y.v1")
                .iter()
                .any(|e| e.contains("square brackets"))
        );
        assert!(
            errs("SELECT c/uid/value FROM EHR e WHERE c/name/value = 'abc")[0]
                .contains("Unterminated")
        );
    }

    #[test]
    fn trailing_semicolon_is_fine() {
        ok("SELECT e/ehr_id/value FROM EHR e LIMIT 1;");
    }

    #[test]
    fn warns_without_limit_but_not_for_count() {
        assert!(ok("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c")
            .warnings
            .iter()
            .any(|w| w.contains("No LIMIT")));
        assert!(
            ok("SELECT COUNT(c/uid/value) FROM EHR e CONTAINS COMPOSITION c")
                .warnings
                .is_empty()
        );
    }

    #[test]
    fn warns_on_ehr_level_where_like_and_order_by() {
        let l = ok("SELECT e/ehr_id/value FROM EHR e WHERE e/ehr_id/value LIKE 'ab%' LIMIT 5");
        assert!(
            l.warnings.iter().any(|w| w.contains("LIKE")),
            "{:?}",
            l.warnings
        );
        let l = ok("SELECT e/ehr_id/value FROM EHR e ORDER BY e/time_created/value LIMIT 5");
        assert!(
            l.warnings.iter().any(|w| w.contains("ORDER BY")),
            "{:?}",
            l.warnings
        );
        // Equality on ehr_id and ordering by a composition path are fine.
        let l = ok("SELECT c/uid/value FROM EHR e CONTAINS COMPOSITION c WHERE e/ehr_id/value = 'x' ORDER BY c/context/start_time/value LIMIT 5");
        assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    }

    #[test]
    fn hints_match_known_errors() {
        assert!(error_hint("Not implemented: WHERE: identified path").is_some());
        assert!(error_hint("Syntax error at line 1").is_some());
        assert!(error_hint("boom").is_none());
    }

    fn sample_template(snake: bool) -> Value {
        let k = |camel: &str, snk: &str| {
            if snake {
                snk.to_string()
            } else {
                camel.to_string()
            }
        };
        let mut elem = serde_json::Map::new();
        elem.insert("id".into(), json!("systolic"));
        elem.insert("name".into(), json!("Systolic"));
        elem.insert(k("rmType", "rm_type"), json!("DV_QUANTITY"));
        elem.insert(k("aqlPath", "aql_path"), json!("/content[openEHR-EHR-OBSERVATION.blood_pressure.v2]/data[at0001]/events[at0006]/data[at0003]/items[at0004]/value"));
        let mut obs = serde_json::Map::new();
        obs.insert("id".into(), json!("blood_pressure"));
        obs.insert("name".into(), json!("Blood pressure"));
        obs.insert(k("rmType", "rm_type"), json!("OBSERVATION"));
        obs.insert(
            k("nodeId", "node_id"),
            json!("openEHR-EHR-OBSERVATION.blood_pressure.v2"),
        );
        obs.insert(
            k("aqlPath", "aql_path"),
            json!("/content[openEHR-EHR-OBSERVATION.blood_pressure.v2]"),
        );
        obs.insert("children".into(), json!([Value::Object(elem)]));
        let mut root = serde_json::Map::new();
        root.insert("id".into(), json!("vitals"));
        root.insert(k("rmType", "rm_type"), json!("COMPOSITION"));
        root.insert(
            k("nodeId", "node_id"),
            json!("openEHR-EHR-COMPOSITION.encounter.v1"),
        );
        root.insert("children".into(), json!([Value::Object(obs)]));
        json!({ "templateId": "vitals", "tree": Value::Object(root) })
    }

    #[test]
    fn extracts_paths_from_both_key_styles() {
        for snake in [false, true] {
            let p = extract_aql_paths(&sample_template(snake));
            assert_eq!(
                p.composition_archetype_id.as_deref(),
                Some("openEHR-EHR-COMPOSITION.encounter.v1")
            );
            assert_eq!(p.entries.len(), 2, "snake={snake}");
            let arch = &p.entries[0];
            assert_eq!(arch.kind, "archetype");
            assert_eq!(
                arch.contains_example.as_deref(),
                Some("CONTAINS OBSERVATION x [openEHR-EHR-OBSERVATION.blood_pressure.v2]")
            );
            let el = &p.entries[1];
            assert_eq!(el.kind, "element");
            assert_eq!(el.value_attributes, vec!["magnitude", "units"]);
            assert_eq!(
                el.path_in_archetype.as_deref(),
                Some("/data[at0001]/events[at0006]/data[at0003]/items[at0004]/value")
            );
            assert_eq!(
                el.archetype_id.as_deref(),
                Some("openEHR-EHR-OBSERVATION.blood_pressure.v2")
            );
        }
    }

    #[test]
    fn element_paths_always_end_in_value() {
        let wt = json!({"tree": {"id":"r","nodeId":"openEHR-EHR-COMPOSITION.c.v1","aqlPath":"","children":[
            {"id":"t","name":"T","rmType":"DV_TEXT","aqlPath":"/context/other_context[at0001]/items[at0002]"}]}});
        let p = extract_aql_paths(&wt);
        let el = p.entries.iter().find(|e| e.kind == "element").unwrap();
        assert!(el.aql_path.ends_with("/value"));
    }

    #[test]
    fn archetype_class_is_extracted() {
        assert_eq!(
            archetype_class("openEHR-EHR-ACTION.medication.v1"),
            Some("ACTION")
        );
    }
}
