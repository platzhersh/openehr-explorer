//! HL7 FHIR terminology server registry (OEH-152).
//!
//! Feeds the searchable terminology-server picker. The master registry lists
//! sub-registries (HL7, HL7 Switzerland, …), each listing servers with their
//! endpoints per FHIR version. Fetched here rather than in the webview to
//! avoid CORS. Cached on disk for 24 h; falls back to a stale cache, then to
//! a snapshot bundled at build time, so the picker never blocks on the network.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MASTER_URL: &str =
    "https://raw.githubusercontent.com/FHIR/ig-registry/master/tx-servers.json";
const CACHE_TTL_SECS: i64 = 24 * 60 * 60;
const BUNDLED_SNAPSHOT: &str = include_str!("../../resources/tx-servers-snapshot.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawVersion {
    version: String,
    url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawServer {
    name: String,
    #[serde(default)]
    access_info: Option<String>,
    #[serde(default)]
    authoritative: Vec<String>,
    #[serde(default, rename = "fhirVersions")]
    fhir_versions: Vec<RawVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RegistryDoc {
    code: String,
    name: String,
    #[serde(default)]
    servers: Vec<RawServer>,
}

/// On-disk shape of both the cache and the bundled snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Snapshot {
    fetched_at: i64,
    registries: Vec<RegistryDoc>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TxServer {
    pub name: String,
    pub url: String,
    pub fhir_version: String,
    pub registry_code: String,
    pub registry_name: String,
    pub access_info: Option<String>,
    pub requires_auth: bool,
    pub authoritative: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TxServerList {
    pub servers: Vec<TxServer>,
    /// `"network"`, `"cache"` or `"bundled"`.
    pub source: String,
    pub fetched_at: i64,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn is_r4(version: &str) -> bool {
    let v = version.trim();
    v.eq_ignore_ascii_case("r4") || v.starts_with("4.0")
}

fn needs_auth(access_info: Option<&str>) -> bool {
    access_info.is_some_and(|a| {
        let a = a.to_lowercase();
        a.contains("api key") || a.contains("requires") || a.contains("authentication")
    })
}

/// De-duplication key: scheme and host are case-insensitive, while userinfo,
/// path, query and fragment are not (RFC 3986), so only the former are
/// lowercased. The authority ends at the first `/`, `?` or `#`.
fn dedupe_key(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(authority_end);
    let (userinfo, host) = match authority.rfind('@') {
        Some(i) => authority.split_at(i + 1),
        None => ("", authority),
    };
    format!(
        "{}://{}{}{}",
        scheme.to_lowercase(),
        userinfo,
        host.to_lowercase(),
        tail
    )
}

/// Flattens registries into one R4 endpoint per server, de-duplicated by URL.
fn flatten(registries: &[RegistryDoc]) -> Vec<TxServer> {
    let mut out: Vec<TxServer> = Vec::new();
    for reg in registries {
        for s in &reg.servers {
            for v in s.fhir_versions.iter().filter(|v| is_r4(&v.version)) {
                let url = v.url.trim().trim_end_matches('/').to_string();
                if url.is_empty() || out.iter().any(|e| dedupe_key(&e.url) == dedupe_key(&url)) {
                    continue;
                }
                out.push(TxServer {
                    name: s.name.clone(),
                    url,
                    fhir_version: "R4".to_string(),
                    registry_code: reg.code.clone(),
                    registry_name: reg.name.clone(),
                    access_info: s.access_info.clone(),
                    requires_auth: needs_auth(s.access_info.as_deref()),
                    authoritative: s.authoritative.clone(),
                });
            }
        }
    }
    out
}

fn cache_path() -> PathBuf {
    let dir = crate::settings::dirs_config_dir().join("openehr-explorer");
    fs::create_dir_all(&dir).ok();
    dir.join("tx-registry-cache.json")
}

async fn read_cache() -> Option<Snapshot> {
    let data = tokio::fs::read_to_string(cache_path()).await.ok()?;
    serde_json::from_str(&data).ok()
}

fn bundled() -> Snapshot {
    serde_json::from_str(BUNDLED_SNAPSHOT).expect("bundled tx snapshot is valid")
}

async fn fetch_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T, String> {
    let res = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("{url}: HTTP {}", res.status()));
    }
    res.json::<T>().await.map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct MasterRegistry {
    code: String,
    name: String,
    url: String,
}

#[derive(Deserialize)]
struct MasterDoc {
    registries: Vec<MasterRegistry>,
}

#[derive(Deserialize)]
struct SubDoc {
    #[serde(default)]
    servers: Vec<RawServer>,
}

/// Fetches the master registry plus every sub-registry. Fails if the master
/// can't be read or any sub-registry fails, so a partial list is never cached.
async fn fetch_registries() -> Result<Snapshot, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let master: MasterDoc = fetch_json(&client, MASTER_URL).await?;
    let mut set = tokio::task::JoinSet::new();
    for (i, r) in master.registries.into_iter().enumerate() {
        let client = client.clone();
        set.spawn(async move {
            let doc: SubDoc = fetch_json(&client, &r.url).await?;
            Ok::<_, String>((
                i,
                RegistryDoc {
                    code: r.code,
                    name: r.name,
                    servers: doc.servers,
                },
            ))
        });
    }
    let mut docs = Vec::new();
    while let Some(joined) = set.join_next().await {
        docs.push(joined.map_err(|e| e.to_string())??);
    }
    docs.sort_by_key(|(i, _)| *i);
    Ok(Snapshot {
        fetched_at: now_secs(),
        registries: docs.into_iter().map(|(_, d)| d).collect(),
    })
}

fn list_from(snapshot: &Snapshot, source: &str) -> TxServerList {
    TxServerList {
        servers: flatten(&snapshot.registries),
        source: source.to_string(),
        fetched_at: snapshot.fetched_at,
    }
}

/// Lists R4 terminology servers from the HL7 registry. `refresh` skips a
/// fresh cache. Never errors: falls back to stale cache, then bundled data.
#[tauri::command]
pub async fn list_tx_servers(refresh: bool) -> Result<TxServerList, String> {
    let cached = read_cache().await;
    if let Some(c) = cached.as_ref().filter(|c| !c.registries.is_empty()) {
        if !refresh && now_secs() - c.fetched_at < CACHE_TTL_SECS {
            return Ok(list_from(c, "cache"));
        }
    }
    match fetch_registries().await {
        Ok(snap) if !flatten(&snap.registries).is_empty() => {
            if let Ok(data) = serde_json::to_string(&snap) {
                tokio::fs::write(cache_path(), data).await.ok();
            }
            Ok(list_from(&snap, "network"))
        }
        _ => match cached.filter(|c| !c.registries.is_empty()) {
            Some(c) => Ok(list_from(&c, "cache")),
            None => Ok(list_from(&bundled(), "bundled")),
        },
    }
}

/// Calls `{url}/metadata` on a terminology server and summarises the result.
#[tauri::command]
pub async fn test_tx_server(url: String) -> Result<String, String> {
    let base = url.trim().trim_end_matches('/');
    if !(base.starts_with("http://") || base.starts_with("https://")) {
        return Err("URL must start with http:// or https://".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client
        .get(format!("{base}/metadata?_summary=true"))
        .header("Accept", "application/fhir+json")
        .send()
        .await
        .map_err(|e| format!("Could not reach server: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Server answered HTTP {}", res.status()));
    }
    let body: serde_json::Value = res
        .json()
        .await
        .map_err(|_| "Response is not a FHIR CapabilityStatement".to_string())?;
    if body["resourceType"] != "CapabilityStatement"
        && body["resourceType"] != "TerminologyCapabilities"
    {
        return Err("Response is not a FHIR CapabilityStatement".to_string());
    }
    let software = body["software"]["name"]
        .as_str()
        .unwrap_or("unknown software");
    let fhir = body["fhirVersion"].as_str().unwrap_or("?");
    Ok(format!("Reachable: {software}, FHIR {fhir}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> RegistryDoc {
        serde_json::from_str(
            r#"{"code":"hl7-ch","name":"HL7 Switzerland","servers":[
              {"name":"CH","access_info":"Open","fhirVersions":[
                {"version":"R4","url":"https://tx.fhir.ch/r4/"},
                {"version":"R5","url":"https://tx.fhir.ch/r5"}]},
              {"name":"Keyed","access_info":"This server requires an API Key","fhirVersions":[
                {"version":"4.0.1","url":"https://k.example/fhir"}]},
              {"name":"Dup","fhirVersions":[{"version":"R4","url":"https://TX.fhir.ch/r4"}]}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn flatten_keeps_r4_trims_dedupes_and_flags_auth() {
        let s = flatten(&[doc()]);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].url, "https://tx.fhir.ch/r4");
        assert!(!s[0].requires_auth);
        assert!(s[1].requires_auth);
    }

    #[test]
    fn dedupe_preserves_path_case() {
        let docs: Vec<RegistryDoc> = vec![serde_json::from_str(
            r#"{"code":"x","name":"X","servers":[
              {"name":"A","fhirVersions":[{"version":"R4","url":"https://Example.org/FHIR"}]},
              {"name":"B","fhirVersions":[{"version":"R4","url":"https://example.org/fhir"}]},
              {"name":"C","fhirVersions":[{"version":"R4","url":"HTTPS://EXAMPLE.ORG/FHIR"}]}
            ]}"#,
        )
        .unwrap()];
        let urls: Vec<_> = flatten(&docs).into_iter().map(|s| s.url).collect();
        assert_eq!(
            urls,
            ["https://Example.org/FHIR", "https://example.org/fhir"]
        );
    }

    #[test]
    fn dedupe_preserves_userinfo_and_query_case() {
        let key = dedupe_key;
        assert_ne!(
            key("https://User@example.org/x"),
            key("https://user@example.org/x")
        );
        assert_ne!(
            key("https://example.org?view=A"),
            key("https://example.org?view=a")
        );
        assert_ne!(key("https://example.org#A"), key("https://example.org#a"));
        assert_eq!(
            key("HTTPS://User@EXAMPLE.org/x"),
            key("https://User@example.org/x")
        );
    }

    #[test]
    fn bundled_snapshot_has_swiss_server() {
        let s = flatten(&bundled().registries);
        assert!(s.iter().any(|x| x.url == "https://tx.fhir.ch/r4"));
    }
}
