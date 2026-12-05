//! Result export, ported from `serializeResults` in `AqlRunner.vue`: CSV (with a leading `#` row-number column,
//! every cell quoted), TSV (for pasting into a spreadsheet) and JSON (array of objects keyed by column).

use serde_json::{Map, Value};

/// The grid shows SQL-ish `—` for JSON null; exports write an empty cell instead.
const NULL_GLYPH: &str = "—";

fn cell(s: &str) -> &str {
    if s == NULL_GLYPH { "" } else { s }
}

pub fn csv<'a>(columns: &[impl AsRef<str>], rows: impl Iterator<Item = &'a [impl AsRef<str> + 'a]>) -> String {
    let mut out = String::from("#");
    for c in columns {
        out.push(',');
        out.push_str(c.as_ref());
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

pub fn tsv<'a>(columns: &[impl AsRef<str>], rows: impl Iterator<Item = &'a [impl AsRef<str> + 'a]>) -> String {
    let clean = |s: &str| cell(s).split(|c| matches!(c, '\t' | '\r' | '\n')).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let mut lines = vec![columns.iter().map(|c| c.as_ref()).collect::<Vec<_>>().join("\t")];
    lines.extend(rows.map(|r| r.iter().map(|v| clean(v.as_ref())).collect::<Vec<_>>().join("\t")));
    lines.join("\n")
}

pub fn json<'a>(columns: &[impl AsRef<str>], rows: impl Iterator<Item = &'a [impl AsRef<str> + 'a]>) -> String {
    let objects: Vec<Value> = rows
        .map(|r| {
            let mut m = Map::new();
            for (i, c) in columns.iter().enumerate() {
                let v = r.get(i).map(|v| v.as_ref()).unwrap_or(NULL_GLYPH);
                m.insert(c.as_ref().to_string(), if v == NULL_GLYPH { Value::Null } else { Value::String(v.to_string()) });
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
        vec![vec!["a\"b".into(), "—".into()], vec!["x,y".into(), "line1\nline2\tz".into()]]
    }

    #[test]
    fn csv_quotes_every_cell_and_numbers_rows() {
        let r = rows();
        let out = csv(&["c1", "c2"], r.iter().map(|v| v.as_slice()));
        assert_eq!(out, "#,c1,c2\n1,\"a\"\"b\",\"\"\n2,\"x,y\",\"line1\nline2\tz\"");
    }

    #[test]
    fn tsv_flattens_tabs_and_newlines() {
        let r = rows();
        assert_eq!(tsv(&["c1", "c2"], r.iter().map(|v| v.as_slice())), "c1\tc2\na\"b\t\nx,y\tline1 line2 z");
    }

    #[test]
    fn json_keys_rows_by_column_and_maps_null() {
        let r = rows();
        let v: Value = serde_json::from_str(&json(&["c1", "c2"], r.iter().map(|v| v.as_slice()))).unwrap();
        assert_eq!(v[0]["c1"], "a\"b");
        assert!(v[0]["c2"].is_null());
        assert_eq!(v.as_array().unwrap().len(), 2);
    }
}
