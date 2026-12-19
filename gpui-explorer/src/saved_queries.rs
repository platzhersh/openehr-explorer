//! Locally saved AQL queries. Same file and JSON shape as the Tauri app (`<config>/openehr-explorer/saved_queries.json`,
//! `{ "queries": [{ id, name, query, server_id, created_at }] }`), so both apps share one list.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedQuery {
    pub id: String,
    pub name: String,
    pub query: String,
    pub server_id: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize)]
struct Store {
    queries: Vec<SavedQuery>,
}

pub fn path() -> PathBuf {
    crate::profiles::config_dir().join("saved_queries.json")
}

/// A missing file is an empty store; an unreadable or unparsable one is an error, so a bad file is never overwritten by a save.
pub fn load_from(p: &Path) -> Result<Vec<SavedQuery>, String> {
    match std::fs::read_to_string(p) {
        Ok(d) => serde_json::from_str::<Store>(&d)
            .map(|s| s.queries)
            .map_err(|e| format!("{} is not valid: {e}", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", p.display())),
    }
}

/// Re-read the shared file, apply one change, write it back and return the result. Working from the file rather than a
/// possibly stale in-memory copy keeps queries the Tauri app saved in the meantime.
pub fn mutate(
    p: &Path,
    change: impl FnOnce(&mut Vec<SavedQuery>),
) -> Result<Vec<SavedQuery>, String> {
    let mut all = load_from(p)?;
    change(&mut all);
    save_to(p, &all)?;
    Ok(all)
}

pub fn save_to(p: &Path, queries: &[SavedQuery]) -> Result<(), String> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_string_pretty(&Store {
        queries: queries.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    crate::profiles::write_atomic(p, &data, false)
}

/// What the AQL page lists: queries of the active server plus those saved for no particular server (Tauri's rule).
pub fn for_server<'a>(all: &'a [SavedQuery], server_id: Option<&str>) -> Vec<&'a SavedQuery> {
    all.iter()
        .filter(|q| match (server_id, q.server_id.as_deref()) {
            (None, _) => true,
            (Some(s), Some(q)) => s == q,
            (Some(_), None) => true,
        })
        .collect()
}

/// Insert or replace by id (the Tauri `save_query` semantics).
pub fn upsert(all: &mut Vec<SavedQuery>, q: SavedQuery) {
    match all.iter_mut().find(|e| e.id == q.id) {
        Some(e) => *e = q,
        None => all.push(q),
    }
}

pub fn remove(all: &mut Vec<SavedQuery>, id: &str) {
    all.retain(|q| q.id != id);
}

/// UTC `YYYY-MM-DDTHH:MM:SS.mmmZ`, the format `Date.toISOString()` gives the Tauri frontend.
pub fn iso_now() -> String {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    iso_from_millis(d.as_millis() as u64)
}

pub fn iso_from_millis(ms: u64) -> String {
    let (secs, milli) = (ms / 1000, ms % 1000);
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil-from-days (Howard Hinnant).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{milli:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

pub fn new_query(name: &str, query: &str, server_id: Option<&str>) -> SavedQuery {
    SavedQuery {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        query: query.to_string(),
        server_id: server_id.map(String::from),
        created_at: iso_now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(id: &str, server: Option<&str>) -> SavedQuery {
        SavedQuery {
            id: id.into(),
            name: id.into(),
            query: "SELECT 1".into(),
            server_id: server.map(String::from),
            created_at: "t".into(),
        }
    }

    #[test]
    fn reads_the_tauri_file_format() {
        let json = r#"{ "queries": [{ "id": "a", "name": "BP", "query": "SELECT e FROM EHR e", "server_id": null, "created_at": "2026-01-01T00:00:00.000Z" }] }"#;
        let dir = std::env::temp_dir().join(format!("oeh-sq-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("saved_queries.json");
        std::fs::write(&p, json).unwrap();
        let loaded = load_from(&p).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].server_id, None);
        save_to(&p, &loaded).unwrap();
        assert_eq!(load_from(&p).unwrap(), loaded);
        assert!(load_from(&dir.join("missing.json")).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_unreadable_store_is_an_error_and_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("oeh-sq-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("saved_queries.json");
        std::fs::write(&p, "{ not json").unwrap();
        assert!(load_from(&p).is_err());
        assert!(mutate(&p, |all| all.push(q("a", None))).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{ not json");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mutate_keeps_entries_written_by_another_process() {
        let dir = std::env::temp_dir().join(format!("oeh-sq-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("saved_queries.json");
        save_to(&p, &[q("a", None)]).unwrap();
        // Another app saves "b" after this one loaded its list …
        save_to(&p, &[q("a", None), q("b", None)]).unwrap();
        // … so saving "c" must not drop it.
        let all = mutate(&p, |all| all.push(q("c", None))).unwrap();
        assert_eq!(
            all.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        let all = mutate(&p, |all| remove(all, "a")).unwrap();
        assert_eq!(
            all.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(),
            ["b", "c"]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn filters_upserts_and_removes() {
        let mut all = vec![q("a", Some("s1")), q("b", Some("s2")), q("c", None)];
        let ids = |v: Vec<&SavedQuery>| v.into_iter().map(|q| q.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(for_server(&all, Some("s1"))), ["a", "c"]);
        assert_eq!(ids(for_server(&all, None)), ["a", "b", "c"]);
        let mut edited = q("a", Some("s1"));
        edited.name = "renamed".into();
        upsert(&mut all, edited);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].name, "renamed");
        upsert(&mut all, q("d", None));
        assert_eq!(all.len(), 4);
        remove(&mut all, "b");
        assert_eq!(
            all.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(),
            ["a", "c", "d"]
        );
    }

    #[test]
    fn iso_timestamps() {
        assert_eq!(iso_from_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            iso_from_millis(1_709_210_096_789),
            "2024-02-29T12:34:56.789Z"
        );
        assert_eq!(iso_from_millis(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }
}
