//! Result export, ported from `serializeResults` in `AqlRunner.vue`: CSV (with a leading `#` row-number column,
//! every cell quoted), TSV (for pasting into a spreadsheet) and JSON (array of objects keyed by column).

use serde_json::{Map, Value};

/// The grid shows SQL-ish `—` for JSON null; exports write an empty cell instead.
const NULL_GLYPH: &str = "—";

fn cell(s: &str) -> &str {
    if s == NULL_GLYPH {
        ""
    } else {
        s
    }
}

/// Headings are quoted only when they have to be (a comma, quote or line break would shift the columns).
fn csv_heading(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// JSON object keys must be unique: repeated column names become `name`, `name_2`, `name_3`, …
fn unique_keys(columns: &[impl AsRef<str>]) -> Vec<String> {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut out: Vec<String> = Vec::with_capacity(columns.len());
    for c in columns {
        let n = seen.entry(c.as_ref().to_string()).or_insert(0);
        *n += 1;
        let mut key = if *n == 1 {
            c.as_ref().to_string()
        } else {
            format!("{}_{}", c.as_ref(), n)
        };
        while out.contains(&key) {
            key.push('_');
        }
        out.push(key);
    }
    out
}

pub fn csv<'a>(
    columns: &[impl AsRef<str>],
    rows: impl Iterator<Item = &'a [impl AsRef<str> + 'a]>,
) -> String {
    let mut out = String::from("#");
    for c in columns {
        out.push(',');
        out.push_str(&csv_heading(c.as_ref()));
    }
    for (i, row) in rows.enumerate() {
        out.push('\n');
        out.push_str(&(i + 1).to_string());
        for v in row {
            out.push_str(",\"");
            out.push_str(&cell(v.as_ref()).replace('"', "\"\""));
            out.push('"');
        }
    }
    out
}

pub fn tsv<'a>(
    columns: &[impl AsRef<str>],
    rows: impl Iterator<Item = &'a [impl AsRef<str> + 'a]>,
) -> String {
    let clean = |s: &str| {
        cell(s)
            .split(|c| matches!(c, '\t' | '\r' | '\n'))
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut lines = vec![columns
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join("\t")];
    lines.extend(rows.map(|r| {
        r.iter()
            .map(|v| clean(v.as_ref()))
            .collect::<Vec<_>>()
            .join("\t")
    }));
    lines.join("\n")
}

pub fn json<'a>(
    columns: &[impl AsRef<str>],
    rows: impl Iterator<Item = &'a [impl AsRef<str> + 'a]>,
) -> String {
    let keys = unique_keys(columns);
    let objects: Vec<Value> = rows
        .map(|r| {
            let mut m = Map::new();
            for (i, key) in keys.iter().enumerate() {
                let v = r.get(i).map(AsRef::as_ref).unwrap_or(NULL_GLYPH);
                m.insert(
                    key.clone(),
                    if v == NULL_GLYPH {
                        Value::Null
                    } else {
                        Value::String(v.to_string())
                    },
                );
            }
            Value::Object(m)
        })
        .collect();
    serde_json::to_string_pretty(&objects).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Vec<String>> {
        vec![
            vec!["a\"b".into(), "—".into()],
            vec!["x,y".into(), "line1\nline2\tz".into()],
        ]
    }

    #[test]
    fn csv_quotes_every_cell_and_numbers_rows() {
        let r = rows();
        let out = csv(&["c1", "c2"], r.iter().map(|v| v.as_slice()));
        assert_eq!(
            out,
            "#,c1,c2\n1,\"a\"\"b\",\"\"\n2,\"x,y\",\"line1\nline2\tz\""
        );
    }

    #[test]
    fn csv_headings_are_quoted_when_needed() {
        let r = vec![vec!["x".to_string(), "y".to_string()]];
        let out = csv(&["last,name", "plain"], r.iter().map(|v| v.as_slice()));
        assert_eq!(out, "#,\"last,name\",plain\n1,\"x\",\"y\"");
    }

    #[test]
    fn json_keeps_duplicate_column_names() {
        let r = vec![vec!["A".to_string(), "B".to_string()]];
        let v: Value =
            serde_json::from_str(&json(&["value", "value"], r.iter().map(|v| v.as_slice())))
                .unwrap();
        assert_eq!(v[0]["value"], "A");
        assert_eq!(v[0]["value_2"], "B");
    }

    #[test]
    fn tsv_flattens_tabs_and_newlines() {
        let r = rows();
        assert_eq!(
            tsv(&["c1", "c2"], r.iter().map(|v| v.as_slice())),
            "c1\tc2\na\"b\t\nx,y\tline1 line2 z"
        );
    }

    #[test]
    fn json_keys_rows_by_column_and_maps_null() {
        let r = rows();
        let v: Value =
            serde_json::from_str(&json(&["c1", "c2"], r.iter().map(|v| v.as_slice()))).unwrap();
        assert_eq!(v[0]["c1"], "a\"b");
        assert!(v[0]["c2"].is_null());
        assert_eq!(v.as_array().unwrap().len(), 2);
    }
}
