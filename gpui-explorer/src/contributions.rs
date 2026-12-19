//! Contributions, ported from `EhrBrowser.vue` (the reconstructed *Contributions* tab) and `ContributionViewer.vue`.
//! openEHR has no "list contributions" call, so the list is rebuilt from the revision histories of the EHR_STATUS, the
//! DIRECTORY and every composition; each version is resolved to the CONTRIBUTION it was committed in and versions that
//! share one are grouped. Pure so it can be unit-tested; the HTTP calls are in `net.rs`.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    EhrStatus,
    Directory,
    Composition,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::EhrStatus => "EHR_STATUS",
            Source::Directory => "DIRECTORY",
            Source::Composition => "Composition",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    pub source: Source,
    /// For a composition: its template id / name / uid.
    pub detail: Option<String>,
    pub version_id: String,
}

/// One version out of a revision history, tagged with what it is a version of.
#[derive(Debug, Clone, PartialEq)]
pub struct Sourced {
    pub component: Component,
    pub change_type: Option<String>,
    pub committer: Option<String>,
    pub time_committed: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// `None` = the server gave no contribution reference for this version (it is shown on its own).
    pub uid: Option<String>,
    pub components: Vec<Component>,
    pub change_type: Option<String>,
    pub committer: Option<String>,
    pub time_committed: Option<String>,
}

impl Row {
    /// "EHR_STATUS, Composition ×2 (Vital Signs, Problem List)".
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for source in [Source::Composition, Source::EhrStatus, Source::Directory] {
            let of: Vec<&Component> = self
                .components
                .iter()
                .filter(|c| c.source == source)
                .collect();
            if of.is_empty() {
                continue;
            }
            let mut s = source.label().to_string();
            if of.len() > 1 {
                s.push_str(&format!(" ×{}", of.len()));
            }
            let details: Vec<&str> = of.iter().filter_map(|c| c.detail.as_deref()).collect();
            if !details.is_empty() {
                s.push_str(&format!(" ({})", details.join(", ")));
            }
            parts.push(s);
        }
        parts.join(", ")
    }
}

/// Groups resolved `(version, contribution uid)` pairs into one row per contribution (`groupByContribution`): versions that
/// share a uid become one row, a version without a uid keeps its own row. Newest first; rows without a time go last.
pub fn group(entries: Vec<(Sourced, Option<String>)>) -> Vec<Row> {
    let mut grouped: Vec<Row> = Vec::new();
    let mut ungrouped: Vec<Row> = Vec::new();
    for (sv, uid) in entries {
        if let Some(existing) = uid
            .as_ref()
            .and_then(|u| grouped.iter_mut().find(|r| r.uid.as_ref() == Some(u)))
        {
            existing.components.push(sv.component);
            continue;
        }
        let row = Row {
            uid: uid.clone(),
            components: vec![sv.component],
            change_type: sv.change_type,
            committer: sv.committer,
            time_committed: sv.time_committed,
        };
        if uid.is_some() {
            grouped.push(row)
        } else {
            ungrouped.push(row)
        }
    }
    grouped.extend(ungrouped);
    // Stable sort: equal (or missing) times keep their grouped-first order.
    grouped.sort_by(|a, b| {
        b.time_committed
            .as_deref()
            .unwrap_or("")
            .cmp(a.time_committed.as_deref().unwrap_or(""))
    });
    grouped
}

/// `contribution.id.value` of a `GET …/version/{uid}` answer.
pub fn version_contribution_uid(body: &Value) -> Option<String> {
    body.get("contribution")?
        .get("id")?
        .get("value")?
        .as_str()
        .map(String::from)
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionRef {
    pub id: String,
    /// COMPOSITION, EHR_STATUS, … when the server says.
    pub kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Audit {
    pub system_id: Option<String>,
    pub committer: Option<String>,
    pub time_committed: Option<String>,
    pub change_type: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub uid: String,
    pub audit: Option<Audit>,
    pub versions: Vec<VersionRef>,
}

fn nested(v: &Value, outer: &str, inner: &str) -> Option<String> {
    v.get(outer)?.get(inner)?.as_str().map(String::from)
}

/// `GET /ehr/{ehr}/contribution/{uid}` (`parse_contribution` of the Tauri backend).
pub fn parse_contribution(body: &Value) -> Detail {
    Detail {
        uid: nested(body, "uid", "value").unwrap_or_default(),
        audit: body.get("audit").map(|a| Audit {
            system_id: a.get("system_id").and_then(Value::as_str).map(String::from),
            committer: nested(a, "committer", "name"),
            time_committed: nested(a, "time_committed", "value"),
            change_type: nested(a, "change_type", "value"),
            description: nested(a, "description", "value"),
        }),
        versions: body
            .get("versions")
            .and_then(Value::as_array)
            .map(|vs| {
                vs.iter()
                    .map(|v| VersionRef {
                        id: nested(v, "id", "value").unwrap_or_default(),
                        kind: v.get("type").and_then(Value::as_str).map(String::from),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sv(source: Source, detail: Option<&str>, version: &str, time: Option<&str>) -> Sourced {
        Sourced {
            component: Component {
                source,
                detail: detail.map(String::from),
                version_id: version.into(),
            },
            change_type: Some("creation".into()),
            committer: Some("Dr. A".into()),
            time_committed: time.map(String::from),
        }
    }

    #[test]
    fn versions_sharing_a_contribution_become_one_row_and_unresolved_ones_stay_single() {
        let rows = group(vec![
            (
                sv(
                    Source::EhrStatus,
                    None,
                    "s::1",
                    Some("2026-01-01T00:00:00Z"),
                ),
                Some("c1".into()),
            ),
            (
                sv(
                    Source::Composition,
                    Some("Vital Signs"),
                    "v::1",
                    Some("2026-01-01T00:00:01Z"),
                ),
                Some("c1".into()),
            ),
            (
                sv(
                    Source::Composition,
                    Some("Vital Signs"),
                    "v::2",
                    Some("2026-03-01T00:00:00Z"),
                ),
                Some("c2".into()),
            ),
            (
                sv(
                    Source::Directory,
                    None,
                    "d::1",
                    Some("2026-02-01T00:00:00Z"),
                ),
                None,
            ),
        ]);
        assert_eq!(
            rows.iter().map(|r| r.uid.as_deref()).collect::<Vec<_>>(),
            vec![Some("c2"), None, Some("c1")],
            "newest first"
        );
        let c1 = rows
            .iter()
            .find(|r| r.uid.as_deref() == Some("c1"))
            .unwrap();
        assert_eq!(c1.components.len(), 2);
        assert_eq!(
            c1.time_committed.as_deref(),
            Some("2026-01-01T00:00:00Z"),
            "audit comes from the first version of the group"
        );
        assert_eq!(c1.summary(), "Composition (Vital Signs), EHR_STATUS");
    }

    #[test]
    fn summary_counts_repeated_sources() {
        let r = Row {
            uid: None,
            components: vec![
                sv(Source::Composition, Some("A"), "1", None).component,
                sv(Source::Composition, Some("B"), "2", None).component,
            ],
            change_type: None,
            committer: None,
            time_committed: None,
        };
        assert_eq!(r.summary(), "Composition ×2 (A, B)");
    }

    #[test]
    fn rows_without_a_time_sort_last() {
        let rows = group(vec![
            (sv(Source::EhrStatus, None, "a", None), Some("x".into())),
            (
                sv(Source::Directory, None, "b", Some("2026-01-01T00:00:00Z")),
                Some("y".into()),
            ),
        ]);
        assert_eq!(rows[0].uid.as_deref(), Some("y"));
    }

    #[test]
    fn contribution_reference_of_a_version() {
        assert_eq!(
            version_contribution_uid(&json!({ "contribution": { "id": { "value": "c-1" } } }))
                .as_deref(),
            Some("c-1")
        );
        assert_eq!(version_contribution_uid(&json!({ "uid": {} })), None);
    }

    #[test]
    fn parses_a_contribution() {
        let d = parse_contribution(&json!({
            "uid": { "value": "c-1" },
            "versions": [{ "id": { "value": "v::1" }, "type": "COMPOSITION" }, { "id": { "value": "s::1" } }],
            "audit": { "system_id": "sys", "committer": { "name": "Silvia" }, "time_committed": { "value": "2026-08-25T10:00:00Z" }, "change_type": { "value": "creation" }, "description": { "value": "Initial" } }
        }));
        assert_eq!(d.uid, "c-1");
        assert_eq!(
            d.versions,
            vec![
                VersionRef {
                    id: "v::1".into(),
                    kind: Some("COMPOSITION".into())
                },
                VersionRef {
                    id: "s::1".into(),
                    kind: None
                }
            ]
        );
        let a = d.audit.unwrap();
        assert_eq!(
            (
                a.committer.as_deref(),
                a.change_type.as_deref(),
                a.description.as_deref(),
                a.system_id.as_deref()
            ),
            (
                Some("Silvia"),
                Some("creation"),
                Some("Initial"),
                Some("sys")
            )
        );
        assert!(parse_contribution(&json!({ "uid": { "value": "x" } }))
            .audit
            .is_none());
    }
}
