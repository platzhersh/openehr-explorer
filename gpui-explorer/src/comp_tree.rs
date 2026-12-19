//! Collapsible tree rows for a structured composition (the Tauri "tree" body view). Pure and unit-tested.
use serde_json::Value;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// An object or array: `open` is whether its children are listed.
    Branch {
        open: bool,
        count: usize,
        tag: String,
    },
    Leaf {
        text: String,
        kind: Leaf,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    Str,
    Num,
    Lit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub depth: usize,
    /// JSON-pointer-like id of the node, used as the collapse key.
    pub path: String,
    pub label: String,
    pub kind: Kind,
}

/// The rows to show. Everything is open except the paths in `closed`.
pub fn rows(root: &Value, closed: &HashSet<String>) -> Vec<Row> {
    let mut w = Walk {
        closed,
        out: Vec::new(),
    };
    w.node(root, "", "composition".to_string(), 0);
    w.out
}

/// Every branch path, so "Collapse all" can close the lot.
pub fn branch_paths(root: &Value) -> Vec<String> {
    let mut out = Vec::new();
    collect(root, "", &mut out);
    out
}

fn collect(v: &Value, path: &str, out: &mut Vec<String>) {
    for (k, c) in children(v) {
        let p = format!("{path}/{k}");
        if matches!(c, Value::Object(_) | Value::Array(_)) {
            out.push(p.clone());
            collect(c, &p, out);
        }
    }
    if matches!(v, Value::Object(_) | Value::Array(_)) && path.is_empty() {
        out.push(String::new());
    }
}

fn children(v: &Value) -> Vec<(String, &Value)> {
    match v {
        Value::Object(m) => m.iter().map(|(k, c)| (k.clone(), c)).collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, c)| (i.to_string(), c))
            .collect(),
        _ => Vec::new(),
    }
}

struct Walk<'a> {
    closed: &'a HashSet<String>,
    out: Vec<Row>,
}

impl Walk<'_> {
    fn node(&mut self, v: &Value, path: &str, label: String, depth: usize) {
        if !matches!(v, Value::Object(_) | Value::Array(_)) {
            self.out.push(Row {
                depth,
                path: path.to_string(),
                label,
                kind: leaf(v),
            });
            return;
        }
        let kids = children(v);
        let open = !self.closed.contains(path);
        self.out.push(Row {
            depth,
            path: path.to_string(),
            label,
            kind: Kind::Branch {
                open,
                count: kids.len(),
                tag: tag(v),
            },
        });
        if open {
            for (k, c) in kids {
                self.node(c, &format!("{path}/{k}"), k, depth + 1);
            }
        }
    }
}

fn leaf(v: &Value) -> Kind {
    match v {
        Value::String(s) => Kind::Leaf {
            text: format!("\"{s}\""),
            kind: Leaf::Str,
        },
        Value::Number(n) => Kind::Leaf {
            text: n.to_string(),
            kind: Leaf::Num,
        },
        other => Kind::Leaf {
            text: other.to_string(),
            kind: Leaf::Lit,
        },
    }
}

/// A short description of an RM node: its type, node id and name, whichever are present.
fn tag(v: &Value) -> String {
    let Value::Object(m) = v else {
        return String::new();
    };
    let s = |k: &str| m.get(k).and_then(Value::as_str).map(str::to_string);
    let name = m
        .get("name")
        .and_then(|n| n.get("value"))
        .and_then(Value::as_str)
        .map(str::to_string);
    [
        s("_type"),
        s("archetype_node_id"),
        name.map(|n| format!("“{n}”")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({"_type":"COMPOSITION","name":{"value":"Vitals"},"content":[{"_type":"OBSERVATION","archetype_node_id":"openEHR-EHR-OBSERVATION.pulse.v2","n":1}]})
    }

    #[test]
    fn everything_is_open_by_default() {
        let r = rows(&sample(), &HashSet::new());
        assert_eq!(r[0].label, "composition");
        assert!(r.iter().any(|x| x.label == "n"
            && x.kind
                == Kind::Leaf {
                    text: "1".into(),
                    kind: Leaf::Num
                }));
        assert!(r.iter().any(|x| x.path == "/content/0/archetype_node_id"));
    }

    #[test]
    fn closing_a_branch_hides_its_children_only() {
        let closed: HashSet<String> = ["/content".to_string()].into();
        let r = rows(&sample(), &closed);
        assert!(r.iter().any(|x| x.path == "/content"
            && matches!(
                x.kind,
                Kind::Branch {
                    open: false,
                    count: 1,
                    ..
                }
            )));
        assert!(!r.iter().any(|x| x.path.starts_with("/content/")));
        assert!(r.iter().any(|x| x.path == "/name/value"));
    }

    #[test]
    fn branches_are_tagged_with_type_node_and_name() {
        let r = rows(&sample(), &HashSet::new());
        let Kind::Branch { tag, .. } = &r[0].kind else {
            panic!()
        };
        assert_eq!(tag, "COMPOSITION · “Vitals”");
        let obs = r.iter().find(|x| x.path == "/content/0").unwrap();
        let Kind::Branch { tag, .. } = &obs.kind else {
            panic!()
        };
        assert_eq!(tag, "OBSERVATION · openEHR-EHR-OBSERVATION.pulse.v2");
    }

    #[test]
    fn collapse_all_lists_every_branch_including_the_root() {
        let mut p = branch_paths(&sample());
        p.sort();
        assert_eq!(p, vec!["", "/content", "/content/0", "/name"]);
        let closed: HashSet<String> = p.into_iter().collect();
        assert_eq!(rows(&sample(), &closed).len(), 1);
    }
}
