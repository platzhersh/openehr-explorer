//! The EHR's DIRECTORY (a FOLDER tree of OBJECT_REFs, mostly COMPOSITIONs): the plain model, its conversion to and from the RM JSON
//! the REST API uses, and the flattened rows the viewer draws. Port of `DirectoryTree.vue` and `src/lib/directoryEdit.ts`.
//! All pure and unit-tested; the GPUI glue is in `directory_view.rs`.

use serde_json::{json, Value};
use std::collections::HashSet;

const FOLDER_ARCHETYPE_ID: &str = "openEHR-EHR-FOLDER.generic.v1";
pub const DEFAULT_ITEM_TYPE: &str = "COMPOSITION";
pub const DEFAULT_NAMESPACE: &str = "local";
pub const DEFAULT_SCHEME: &str = "HIER_OBJECT_ID";

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub ty: String,
    pub namespace: String,
    /// The OBJECT_ID variant (`_type`) the id is expressed as.
    pub scheme: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub name: String,
    pub items: Vec<Item>,
    pub folders: Vec<Folder>,
}

impl Item {
    pub fn blank() -> Self {
        Self {
            id: String::new(),
            ty: DEFAULT_ITEM_TYPE.into(),
            namespace: DEFAULT_NAMESPACE.into(),
            scheme: DEFAULT_SCHEME.into(),
        }
    }

    pub fn is_composition(&self) -> bool {
        self.ty == "COMPOSITION"
    }
}

/// `uid.value` of the DIRECTORY version (the `If-Match` / `version_uid` guard of writes).
pub fn version_uid(v: &Value) -> Option<&str> {
    v.get("uid")?.get("value")?.as_str()
}

/// A FOLDER from the server's JSON; missing or malformed fields fall back to empty defaults (the shape is data-driven).
pub fn parse(v: &Value) -> Folder {
    let text = |n: Option<&Value>| n.and_then(Value::as_str).map(String::from);
    Folder {
        name: text(v.get("name").and_then(|n| n.get("value"))).unwrap_or_default(),
        items: v
            .get("items")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|i| Item {
                        id: text(i.get("id").and_then(|x| x.get("value"))).unwrap_or_default(),
                        ty: text(i.get("type")).unwrap_or_else(|| DEFAULT_ITEM_TYPE.into()),
                        namespace: text(i.get("namespace"))
                            .unwrap_or_else(|| DEFAULT_NAMESPACE.into()),
                        scheme: text(i.get("id").and_then(|x| x.get("_type")))
                            .unwrap_or_else(|| DEFAULT_SCHEME.into()),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        folders: v
            .get("folders")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(parse).collect())
            .unwrap_or_default(),
    }
}

/// The FOLDER JSON to send. Items without an id are dropped (an OBJECT_REF needs one, and a half-filled row must not block saving the
/// rest). `archetype_node_id` is mandatory on every FOLDER (EHRBase rejects nested folders without it); `archetype_details` marks the root only.
pub fn to_wire(f: &Folder, root: bool) -> Value {
    let or = |s: &str, d: &str| {
        if s.trim().is_empty() {
            d.to_string()
        } else {
            s.trim().to_string()
        }
    };
    let mut wire = json!({
        "_type": "FOLDER",
        "archetype_node_id": FOLDER_ARCHETYPE_ID,
        "name": { "value": or(&f.name, "(unnamed folder)") },
        "items": f.items.iter().filter(|i| !i.id.trim().is_empty()).map(|i| json!({
            "_type": "OBJECT_REF",
            "id": { "_type": or(&i.scheme, DEFAULT_SCHEME), "value": i.id.trim() },
            "namespace": or(&i.namespace, DEFAULT_NAMESPACE),
            "type": or(&i.ty, DEFAULT_ITEM_TYPE),
        })).collect::<Vec<_>>(),
        "folders": f.folders.iter().map(|s| to_wire(s, false)).collect::<Vec<_>>(),
    });
    if root {
        wire["archetype_details"] = json!({ "_type": "ARCHETYPED", "archetype_id": { "_type": "ARCHETYPE_ID", "value": FOLDER_ARCHETYPE_ID }, "rm_version": "1.0.4" });
    }
    wire
}

/// One line of the viewer.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub depth: usize,
    /// Child indexes from the root; empty for the root folder. Items append their own index.
    pub path: Vec<usize>,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Folder {
        name: String,
        children: usize,
        open: bool,
    },
    Item {
        item: Item,
    },
}

/// The visible rows depth-first: a folder's items first, then its subfolders (as `DirectoryTree.vue`); folders in `collapsed` hide their
/// children. Folders are addressed by their index path (`[1, 0]` = the first subfolder of the second subfolder).
pub fn rows(root: &Folder, collapsed: &HashSet<Vec<usize>>) -> Vec<Row> {
    let mut out = Vec::new();
    walk(root, &mut Vec::new(), collapsed, &mut out);
    out
}

fn walk(f: &Folder, path: &mut Vec<usize>, collapsed: &HashSet<Vec<usize>>, out: &mut Vec<Row>) {
    let open = !collapsed.contains(path);
    out.push(Row {
        depth: path.len(),
        path: path.clone(),
        kind: Kind::Folder {
            name: if f.name.is_empty() {
                "(unnamed folder)".into()
            } else {
                f.name.clone()
            },
            children: f.items.len() + f.folders.len(),
            open,
        },
    });
    if !open {
        return;
    }
    for (i, item) in f.items.iter().enumerate() {
        let mut p = path.clone();
        p.push(i);
        out.push(Row {
            depth: path.len() + 1,
            path: p,
            kind: Kind::Item { item: item.clone() },
        });
    }
    for (i, sub) in f.folders.iter().enumerate() {
        path.push(i);
        walk(sub, path, collapsed, out);
        path.pop();
    }
}

/// An id shortened for display (`DirectoryTree.vue`'s `itemLabel`).
pub fn short_id(id: &str) -> String {
    if id.is_empty() {
        "(unknown)".into()
    } else if id.chars().count() > 12 {
        format!("{}...", id.chars().take(8).collect::<String>())
    } else {
        id.to_string()
    }
}

/// Whether a composition uid (as listed, `uid::system::version`) is the one an OBJECT_REF id points at: the exact version, or the
/// versioned object it is a version of.
pub fn matches_composition(listed_uid: &str, ref_id: &str) -> bool {
    !ref_id.is_empty() && (listed_uid == ref_id || listed_uid.starts_with(&format!("{ref_id}::")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({ "_type": "FOLDER", "uid": { "value": "e::s::2" }, "name": { "value": "Patient Record" },
            "items": [{ "_type": "OBJECT_REF", "id": { "_type": "HIER_OBJECT_ID", "value": "c1" }, "namespace": "local", "type": "COMPOSITION" }],
            "folders": [{ "name": { "value": "Visits" }, "items": [{ "id": { "value": "c2" }, "type": "COMPOSITION" }], "folders": [{ "name": { "value": "Deep" } }] }] })
    }

    #[test]
    fn parses_nested_folders_with_defaults() {
        let f = parse(&sample());
        assert_eq!(f.name, "Patient Record");
        assert_eq!(
            f.items[0],
            Item {
                id: "c1".into(),
                ty: "COMPOSITION".into(),
                namespace: "local".into(),
                scheme: "HIER_OBJECT_ID".into()
            }
        );
        assert_eq!(f.folders[0].items[0].namespace, DEFAULT_NAMESPACE);
        assert_eq!(f.folders[0].folders[0].name, "Deep");
        assert_eq!(parse(&json!({})), Folder::default());
        assert_eq!(version_uid(&sample()), Some("e::s::2"));
    }

    #[test]
    fn wire_roundtrip_keeps_the_tree() {
        let f = parse(&sample());
        assert_eq!(parse(&to_wire(&f, true)), f);
    }

    #[test]
    fn wire_marks_only_the_root_archetyped_and_every_folder_with_a_node_id() {
        let w = to_wire(&parse(&sample()), true);
        assert_eq!(
            w["archetype_details"]["archetype_id"]["value"],
            json!(FOLDER_ARCHETYPE_ID)
        );
        assert_eq!(w["archetype_node_id"], json!(FOLDER_ARCHETYPE_ID));
        assert_eq!(
            w["folders"][0]["archetype_node_id"],
            json!(FOLDER_ARCHETYPE_ID)
        );
        assert!(w["folders"][0].get("archetype_details").is_none());
    }

    #[test]
    fn blank_items_are_dropped_and_blank_names_and_fields_get_defaults() {
        let f = Folder {
            name: "  ".into(),
            items: vec![
                Item::blank(),
                Item {
                    id: " c9 ".into(),
                    ty: " ".into(),
                    namespace: "".into(),
                    scheme: "GENERIC_ID".into(),
                },
            ],
            folders: vec![],
        };
        let w = to_wire(&f, false);
        assert_eq!(w["name"]["value"], json!("(unnamed folder)"));
        assert_eq!(w["items"].as_array().unwrap().len(), 1);
        assert_eq!(
            w["items"][0]["id"],
            json!({ "_type": "GENERIC_ID", "value": "c9" })
        );
        assert_eq!(w["items"][0]["type"], json!("COMPOSITION"));
        assert_eq!(w["items"][0]["namespace"], json!("local"));
    }

    #[test]
    fn rows_list_items_before_subfolders_and_honour_collapsing() {
        let f = parse(&sample());
        let all = rows(&f, &HashSet::new());
        let shape: Vec<(usize, &str)> = all
            .iter()
            .map(|r| {
                (
                    r.depth,
                    match &r.kind {
                        Kind::Folder { .. } => "F",
                        Kind::Item { .. } => "I",
                    },
                )
            })
            .collect();
        assert_eq!(
            shape,
            vec![(0, "F"), (1, "I"), (1, "F"), (2, "I"), (2, "F")]
        );
        assert_eq!(all[2].path, vec![0]);
        assert_eq!(all[3].path, vec![0, 0]);
        let mut collapsed = HashSet::new();
        collapsed.insert(vec![0usize]);
        assert_eq!(rows(&f, &collapsed).len(), 3);
        collapsed.insert(vec![]);
        let root_only = rows(&f, &collapsed);
        assert_eq!(root_only.len(), 1);
        assert!(matches!(
            root_only[0].kind,
            Kind::Folder {
                open: false,
                children: 2,
                ..
            }
        ));
    }

    #[test]
    fn shortens_ids_like_the_tauri_tree() {
        assert_eq!(short_id("abcdefghijklmnop"), "abcdefgh...");
        assert_eq!(short_id("short"), "short");
        assert_eq!(short_id(""), "(unknown)");
    }

    #[test]
    fn matches_a_composition_by_version_or_versioned_object() {
        assert!(matches_composition("c1::sys::1", "c1::sys::1"));
        assert!(matches_composition("c1::sys::1", "c1"));
        assert!(!matches_composition("c10::sys::1", "c1"));
        assert!(!matches_composition("c1::sys::1", ""));
    }
}
