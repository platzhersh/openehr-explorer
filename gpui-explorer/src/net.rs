//! REST client for openEHR CDRs. Mirrors what `src-tauri/src/commands/{ehr,template,query}.rs` send:
//! EHR listing via AQL, templates via `/definition/template/adl1.4`, Web Templates, and AQL execution.

use crate::inspector::{self, LogEntry, State};
use crate::search::{self, Criteria, SortDir, SortField};
use reqwest::Method;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Shared Tokio runtime. GPUI has its own executor; futures from here can be awaited from GPUI tasks
/// because `JoinHandle` polling needs no runtime context.
pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("oeh-net")
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

/// What callers need from a logged response (the full body, not the capped log copy).
struct Logged {
    status: u16,
    body: String,
    /// `Location` response header, when present (EHR creation returns the new id there).
    location: Option<String>,
}

struct Ok2xx {
    location: Option<String>,
}

fn new_entry(method: String, url: String) -> LogEntry {
    LogEntry {
        id: inspector::next_id(),
        timestamp_ms: inspector::now_ms(),
        method,
        url,
        request_headers: vec![],
        request_body: None,
        status: 0,
        response_headers: vec![],
        response_body: None,
        duration_ms: 0,
        body_truncated: false,
        state: State::Pending,
        error: None,
    }
}

#[derive(Clone)]
pub enum Auth {
    None,
    Basic { user: String, password: String },
    Bearer(String),
}

#[derive(Clone)]
pub struct Profile {
    pub base_url: String,
    server_type: crate::profiles::ServerType,
    api_prefix: String,
    auth: Auth,
    /// Credentials for vendor admin APIs (EHRBase `/rest/admin`); falls back to `auth` when unset.
    admin_auth: Option<Auth>,
    admin_error: Option<String>,
    /// The profile's own terminology server (overrides the global setting).
    pub terminology_url: Option<String>,
    client: reqwest::Client,
}

#[derive(Clone, Debug)]
pub struct EhrRow {
    pub id: String,
    pub created: String,
    pub system_id: String,
}

/// A search result row (more columns than the plain list).
#[derive(Clone, Debug)]
pub struct SearchHit {
    pub id: String,
    pub created: String,
    pub subject_id: Option<String>,
    pub system_id: Option<String>,
}

pub struct SearchResponse {
    pub hits: Vec<SearchHit>,
    pub limit_reached: bool,
}

pub struct EhrPage {
    pub rows: Vec<EhrRow>,
    pub has_more: bool,
    pub sort_applied: bool,
}

#[derive(Clone, Debug)]
pub struct CompositionRow {
    pub uid: String,
    pub name: String,
    pub template: String,
    pub composer: String,
    pub committed: String,
}

#[derive(Clone, Debug)]
pub struct TemplateRow {
    pub id: String,
    pub concept: String,
    pub archetype: String,
}

#[derive(Clone, Debug)]
pub struct TreeRow {
    pub depth: u8,
    pub label: String,
    pub rm_type: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub ehrs: u64,
    pub compositions: u64,
    pub templates: u64,
}

/// The reconstructed contribution list of an EHR plus what could not be loaded.
#[derive(Debug, Clone)]
pub struct ContributionsLoad {
    pub rows: Vec<crate::contributions::Row>,
    pub warning: Option<String>,
}

/// One entry of a composition's revision history.
#[derive(Clone, Debug, PartialEq)]
pub struct VersionRow {
    pub version_id: String,
    pub preceding: Option<String>,
    pub change_type: Option<String>,
    pub committer: Option<String>,
    pub time_committed: Option<String>,
    pub description: Option<String>,
}

/// The fields of an EHR_STATUS worth showing as a summary (the raw JSON is shown alongside).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EhrStatusSummary {
    pub uid: Option<String>,
    pub subject_id: Option<String>,
    pub subject_namespace: Option<String>,
    pub is_queryable: Option<bool>,
    pub is_modifiable: Option<bool>,
    pub archetype_node_id: Option<String>,
}

/// Extract the summary from an EHR_STATUS (`uid.value`, `subject.external_ref.{id.value,namespace}`, flags).
pub fn parse_ehr_status(v: &Value) -> EhrStatusSummary {
    let text = |p: Option<&Value>| p.and_then(|x| x.as_str()).map(String::from);
    let ext = v.get("subject").and_then(|s| s.get("external_ref"));
    EhrStatusSummary {
        uid: text(v.get("uid").and_then(|u| u.get("value"))),
        subject_id: text(ext.and_then(|e| e.get("id")).and_then(|i| i.get("value"))),
        subject_namespace: text(ext.and_then(|e| e.get("namespace"))),
        is_queryable: v.get("is_queryable").and_then(|b| b.as_bool()),
        is_modifiable: v.get("is_modifiable").and_then(|b| b.as_bool()),
        archetype_node_id: text(v.get("archetype_node_id")),
    }
}

/// Formats and detail levels the example endpoint is asked for (ITS-REST Definition API `format` / `detail_level`).
pub const EXAMPLE_FORMATS: [&str; 4] = ["JSON", "XML", "FLAT", "STRUCTURED"];
pub const EXAMPLE_DETAIL_LEVELS: [&str; 3] = ["required", "medium", "complete"];

/// `Accept` matching the requested example format (same table as the Tauri `example_accept`): FerroEHR wants the spec's FLAT media
/// type, which EHRBase doesn't know; other servers keep `application/json` for FLAT.
pub fn example_accept(format: &str, server_type: crate::profiles::ServerType) -> &'static str {
    match format {
        "XML" => "application/xml",
        "STRUCTURED" => "application/openehr.wt.structured+json",
        "FLAT" if server_type == crate::profiles::ServerType::FerroEhr => {
            "application/openehr.wt.flat+json"
        }
        _ => "application/json",
    }
}

/// Standard Definition API example URL; `detail_level` defaults to `required` in the spec, which strict CDRs honour, so callers ask for `medium`.
pub fn standard_example_url(
    api_root: &str,
    template_id: &str,
    format: &str,
    detail_level: &str,
) -> String {
    format!(
        "{}/definition/template/adl1.4/{}/example?format={}&detail_level={}",
        api_root,
        urlencode(template_id),
        format,
        detail_level
    )
}

/// Better's own example endpoint (`{server root}/rest/v1/template/{id}/example`): input/output is `exampleFilter`, no detail level.
pub fn better_example_url(server_root: &str, template_id: &str, format: &str) -> String {
    format!(
        "{}/rest/v1/template/{}/example?format={}&exampleFilter=INPUT",
        server_root,
        urlencode(template_id),
        format
    )
}

/// Splits a tag filter into the criteria Better ANDs together (port of `parseTagFilter`): `&` separates criteria, `|` inside one
/// means either and is left for the server, so `ward:icu|ward:er & wound` reads as (ICU or ER) and wound.
pub fn parse_tag_filter(input: &str) -> Vec<String> {
    input
        .split('&')
        .map(|c| {
            c.split('|')
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .collect::<Vec<_>>()
                .join("|")
        })
        .filter(|c| !c.is_empty())
        .collect()
}

/// The `templates` array of Better's template list / tag answers; both reply 204 with no body when there is nothing to report.
pub fn parse_better_templates(status: u16, body: &str) -> Result<Vec<Value>, String> {
    if status == 204 {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Value>(body)
        .map_err(|e| format!("Failed to parse templates: {e}"))?
        .get("templates")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| "Unexpected response: no templates list".to_string())
}

pub fn better_template_ids(templates: &[Value]) -> Vec<String> {
    templates
        .iter()
        .filter_map(|t| t.get("templateId")?.as_str().map(String::from))
        .collect()
}

/// Tag name to values, for the first template in the answer.
pub fn first_template_tags(templates: &[Value]) -> std::collections::BTreeMap<String, Vec<String>> {
    templates
        .first()
        .and_then(|t| t.get("tags")?.as_object())
        .map(|tags| {
            tags.iter()
                .map(|(name, values)| {
                    (
                        name.clone(),
                        values
                            .as_array()
                            .map(|vs| {
                                vs.iter()
                                    .filter_map(|v| v.as_str().map(String::from))
                                    .collect()
                            })
                            .unwrap_or_default(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn with_server_said(head: String, body: &str) -> String {
    let said: String = body.trim().chars().take(200).collect();
    if said.is_empty() {
        head
    } else {
        format!("{head}. Server said: {said}")
    }
}

/// Explain a refused template deletion (wording of the Tauri `delete_template_error`).
pub fn delete_template_error(status: u16, body: &str) -> String {
    let reason = match status {
        401 => "the server rejected the credentials; deleting uses the admin credentials of the server profile",
        403 => "the account needs admin rights; add admin credentials to the server profile",
        404 => "the server did not find the template, or its Admin API is not enabled",
        409 | 422 => "the template is still used by at least one composition, so it can't be deleted",
        _ => return format!("Delete failed (HTTP {status}): {body}"),
    };
    with_server_said(format!("Delete failed (HTTP {status}): {reason}"), body)
}

/// Explain a refused retire (`unretire = false`) or unretire (`true`).
pub fn retire_template_error(unretire: bool, status: u16, body: &str) -> String {
    let (verb, noun, state) = if unretire {
        ("Unretire", "unretiring", "not retired")
    } else {
        ("Retire", "retiring", "already retired")
    };
    let reason = match status {
        401 => format!("the server rejected the credentials; {noun} uses the admin credentials of the server profile"),
        403 => "the account needs admin rights; add admin credentials to the server profile".to_string(),
        404 => "the server did not find the template, or its Admin API is not enabled".to_string(),
        409 => format!("the template is {state}"),
        _ => return format!("{verb} failed (HTTP {status}): {body}"),
    };
    with_server_said(format!("{verb} failed (HTTP {status}): {reason}"), body)
}

/// Where a composition version stands in its history (Better Platform `meta`, see the Tauri `CompositionState`).
#[derive(Clone, Debug, PartialEq)]
pub struct CompositionState {
    /// Whether the latest version is a deletion.
    pub deleted: bool,
    /// Whether the version being looked at is the latest one.
    pub is_latest: bool,
    pub latest_uid: String,
}

/// Reads the `meta` answer for the *latest* version against the version on screen. A bare uid (no `::`) stands for the latest.
pub fn parse_composition_state(
    requested_uid: &str,
    body: &str,
) -> Result<CompositionState, String> {
    let json: Value = serde_json::from_str(body)
        .map_err(|e| format!("Failed to parse composition state: {e}"))?;
    let latest_uid = json
        .get("compositionUid")
        .and_then(Value::as_str)
        .ok_or("Composition state has no compositionUid")?
        .to_string();
    let deleted = json
        .get("deleted")
        .and_then(Value::as_bool)
        .ok_or("Composition state has no deleted flag")?;
    let is_latest = !requested_uid.contains("::") || requested_uid == latest_uid;
    Ok(CompositionState {
        deleted,
        is_latest,
        latest_uid,
    })
}

/// The new version uid out of a restore answer.
pub fn parse_restored_uid(body: &str) -> Result<String, String> {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|j| j.get("compositionUid")?.as_str().map(String::from))
        .ok_or_else(|| "Restored, but the server did not return the new version UID".to_string())
}

/// Input of "Create EHR" (the Tauri `CreateEhrRequest`).
#[derive(Clone, Debug, Default)]
pub struct CreateEhr {
    pub subject_namespace: Option<String>,
    pub subject_id: Option<String>,
    pub is_queryable: bool,
    pub is_modifiable: bool,
    pub ehr_id: Option<String>,
}

/// The versioned object uid is the part of a version uid before the first `::`.
pub fn versioned_object_uid(uid: &str) -> &str {
    uid.split("::").next().unwrap_or(uid)
}

fn http_error(status: u16, body: &str) -> String {
    format!("Server returned HTTP {status}: {body}")
}

/// Same extraction as `get_composition_versions`: a bare array or `{ "items": [...] }`; metadata from the first audit.
pub fn parse_versions(body: &Value) -> Vec<VersionRow> {
    let items = body
        .as_array()
        .or_else(|| body.get("items").and_then(|i| i.as_array()))
        .cloned()
        .unwrap_or_default();
    items
        .iter()
        .map(|item| {
            let text = |v: Option<&Value>| v.and_then(|x| x.as_str()).map(String::from);
            let audit = item
                .get("audits")
                .and_then(|a| a.as_array())
                .and_then(|a| a.first());
            VersionRow {
                version_id: text(item.get("version_id").and_then(|v| v.get("value")))
                    .unwrap_or_default(),
                preceding: text(item.get("preceding_version_uid")),
                change_type: text(
                    audit
                        .and_then(|a| a.get("change_type"))
                        .and_then(|c| c.get("value")),
                ),
                committer: text(
                    audit
                        .and_then(|a| a.get("committer"))
                        .and_then(|c| c.get("name")),
                ),
                time_committed: text(
                    audit
                        .and_then(|a| a.get("time_committed"))
                        .and_then(|t| t.get("value")),
                ),
                description: text(
                    audit
                        .and_then(|a| a.get("description"))
                        .and_then(|d| d.get("value")),
                ),
            }
        })
        .collect()
}

/// Index of the newest revision, judged by `time_committed` (ISO-8601 sorts lexicographically) rather than list position,
/// since servers disagree on the order of a revision history. Falls back to the first entry when no times are present.
pub fn latest_version_index(v: &[VersionRow]) -> usize {
    v.iter()
        .enumerate()
        .filter_map(|(i, r)| r.time_committed.as_deref().map(|t| (t, i)))
        .max()
        .map_or(0, |(_, i)| i)
}

/// The EHR_STATUS body for creating an EHR (`POST /ehr`, or `PUT /ehr/{id}` for a custom id).
pub fn build_create_ehr_body(r: &CreateEhr) -> Value {
    let mut status = json!({
        "_type": "EHR_STATUS",
        "archetype_node_id": "openEHR-EHR-EHR_STATUS.generic.v1",
        "archetype_details": { "_type": "ARCHETYPED", "archetype_id": { "_type": "ARCHETYPE_ID", "value": "openEHR-EHR-EHR_STATUS.generic.v1" }, "rm_version": "1.0.4" },
        "name": { "_type": "DV_TEXT", "value": "EHR Status" },
        "subject": { "_type": "PARTY_SELF" },
        "is_queryable": r.is_queryable,
        "is_modifiable": r.is_modifiable,
    });
    if let (Some(id), Some(ns)) = (
        r.subject_id.as_deref().filter(|s| !s.is_empty()),
        r.subject_namespace.as_deref().filter(|s| !s.is_empty()),
    ) {
        status["subject"] = json!({
            "_type": "PARTY_SELF",
            "external_ref": { "_type": "PARTY_REF", "id": { "_type": "GENERIC_ID", "value": id, "scheme": ns }, "namespace": ns, "type": "PERSON" }
        });
    }
    status
}

pub struct AqlOut {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub server_ms: Option<f64>,
}

impl Profile {
    pub fn new(base_url: &str, api_prefix: Option<String>, auth: Auth) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .user_agent("openEHR-Explorer-gpui-poc")
            .build()
            .expect("http client");
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            // `--server` has no profile; Generic and EHRBase share the same FLAT media type.
            server_type: crate::profiles::ServerType::Generic,
            api_prefix: api_prefix.unwrap_or_else(|| "/rest/openehr/v1".to_string()),
            auth,
            admin_auth: None,
            admin_error: None,
            terminology_url: None,
            client,
        }
    }

    /// The serialized server type name (shown in the dashboard's server card).
    pub fn type_name(&self) -> &'static str {
        self.server_type.as_str()
    }

    /// Build a request profile from a stored/resolved server profile (secrets already resolved).
    pub fn from_server(p: &crate::profiles::ServerProfile) -> Self {
        use crate::profiles::AuthMethod;
        let auth = match &p.auth_method {
            AuthMethod::None => Auth::None,
            AuthMethod::Basic { username, password } => Auth::Basic {
                user: username.clone(),
                password: password.clone(),
            },
            AuthMethod::Bearer { token } => Auth::Bearer(token.clone()),
        };
        let mut profile = Self::new(&p.base_url, p.api_path_prefix.clone(), auth);
        profile.server_type = p.server_type;
        profile.admin_auth = p.admin_auth_method.as_ref().map(|a| match a {
            AuthMethod::None => Auth::None,
            AuthMethod::Basic { username, password } => Auth::Basic {
                user: username.clone(),
                password: password.clone(),
            },
            AuthMethod::Bearer { token } => Auth::Bearer(token.clone()),
        });
        profile.admin_error = p.admin_auth_error.clone();
        profile
    }

    /// A profile for requests that need none of its settings (the terminology server is separate), so the Terminology browser also
    /// works with no openEHR server connected.
    pub fn detached() -> Self {
        Self::new("http://localhost", None, Auth::None)
    }

    /// `GET` a terminology server URL through the Request Inspector, without this profile's credentials (they belong to the CDR, not to
    /// the terminology server). Returns the status and body.
    pub async fn terminology_get(&self, url: &str) -> Result<(u16, String), String> {
        let resp = self
            .send_logged(
                self.client
                    .get(url)
                    .header("Accept", "application/fhir+json, application/json"),
            )
            .await?;
        Ok((resp.status, resp.body))
    }

    /// The same check as the Tauri app's "Test Connection": an authenticated GET of the template list; any 2xx passes.
    pub async fn test_http(&self) -> Result<String, String> {
        let url = format!("{}/definition/template/adl1.4", self.api_root());
        let resp = self
            .send_logged(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        if (200..300).contains(&resp.status) {
            Ok(format!("Connected successfully (HTTP {})", resp.status))
        } else {
            Err(format!("Server returned HTTP {}", resp.status))
        }
    }

    /// Same rule as `ServerProfile::api_root()`: the prefix is appended to `base_url`; "" means base_url is the root.
    fn api_root(&self) -> String {
        format!("{}{}", self.base_url, self.api_prefix.trim_end_matches('/'))
    }

    fn req(&self, method: Method, url: &str) -> reqwest::RequestBuilder {
        self.req_with(method, url, &self.auth)
    }

    fn req_with(&self, method: Method, url: &str, auth: &Auth) -> reqwest::RequestBuilder {
        let r = self.client.request(method, url);
        match auth {
            Auth::None => r,
            Auth::Basic { user, password } => r.basic_auth(user, Some(password)),
            Auth::Bearer(t) => r.bearer_auth(t),
        }
    }

    /// Send a request through the Request Inspector (same contract as the Tauri `send_instrumented`): a "pending" entry is
    /// reported before sending and a "complete"/"failed" one with the same id afterwards.
    async fn send_logged(&self, rb: reqwest::RequestBuilder) -> Result<Logged, String> {
        let request = rb.build().map_err(|e| {
            let msg = format!("Failed to build request: {e}");
            let mut entry = new_entry(
                "N/A".into(),
                e.url()
                    .map(|u| u.to_string())
                    .unwrap_or_else(|| "(invalid request)".into()),
            );
            entry.state = State::Failed;
            entry.error = Some(msg.clone());
            inspector::emit(&entry);
            msg
        })?;
        let header_pairs = |h: &reqwest::header::HeaderMap| -> Vec<(String, String)> {
            h.iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("[binary]").to_string()))
                .collect()
        };
        let mut entry = new_entry(request.method().to_string(), request.url().to_string());
        entry.request_headers = inspector::redact_headers(header_pairs(request.headers()));
        entry.request_body = request
            .body()
            .and_then(|b| b.as_bytes())
            .map(|b| String::from_utf8_lossy(b).to_string());
        inspector::emit(&entry);

        let start = Instant::now();
        let fail = |mut entry: LogEntry, message: String| -> String {
            entry.duration_ms = start.elapsed().as_millis() as u64;
            entry.state = State::Failed;
            entry.error = Some(message.clone());
            inspector::emit(&entry);
            message
        };
        let resp = match self.client.execute(request).await {
            Ok(r) => r,
            Err(e) => return Err(fail(entry, format!("Request failed: {e}"))),
        };
        let status = resp.status().as_u16();
        let location = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        let resp_headers = inspector::redact_headers(header_pairs(resp.headers()));
        let body = match resp.text().await {
            Ok(b) => b,
            Err(e) => {
                entry.status = status;
                entry.response_headers = resp_headers;
                return Err(fail(entry, format!("Failed to read response: {e}")));
            }
        };
        // The caller gets the full body; only the log keeps a capped copy.
        let (kept, truncated) = inspector::log_body(&body);
        entry.status = status;
        entry.response_headers = resp_headers;
        entry.response_body = Some(kept);
        entry.body_truncated = truncated;
        entry.duration_ms = start.elapsed().as_millis() as u64;
        entry.state = State::Complete;
        inspector::emit(&entry);
        Ok(Logged {
            status,
            body,
            location,
        })
    }

    async fn send_json(&self, rb: reqwest::RequestBuilder) -> Result<Value, String> {
        let Logged { status, body, .. } = self.send_logged(rb).await?;
        if !(200..300).contains(&status) {
            // One line, so HTML/XML error pages don't blow up the error banner.
            let snippet: String = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(300)
                .collect();
            return Err(format!("Server returned HTTP {}: {}", status, snippet));
        }
        serde_json::from_str(&body).map_err(|e| format!("Failed to parse response: {e}"))
    }

    /// Returns a short human-readable server description.
    pub async fn test_connection(&self) -> Result<String, String> {
        // EHRBase exposes /rest/status outside the openEHR root; other CDRs may not.
        let status_url = format!("{}/rest/status", self.base_url);
        // EHRBase answers /rest/status in XML unless JSON is requested explicitly.
        if let Ok(v) = self
            .send_json(
                self.req(Method::GET, &status_url)
                    .header("Accept", "application/json"),
            )
            .await
        {
            if let Some(ver) = v.get("ehrbase_version").and_then(|x| x.as_str()) {
                return Ok(format!("EHRBase {ver}"));
            }
        }
        // Generic fallback: any authenticated, successful template listing proves reachability + credentials.
        let url = format!("{}/definition/template/adl1.4", self.api_root());
        self.send_json(
            self.req(Method::GET, &url)
                .header("Accept", "application/json"),
        )
        .await?;
        Ok("openEHR CDR".to_string())
    }

    /// POST an AQL query and return the raw JSON result set.
    async fn aql_body(&self, query: &str) -> Result<Value, String> {
        let url = format!("{}/query/aql", self.api_root());
        self.send_json(
            self.req(Method::POST, &url)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .json(&json!({ "q": query })),
        )
        .await
    }

    pub async fn aql(&self, query: &str) -> Result<AqlOut, String> {
        let t = Instant::now();
        let body = self.aql_body(query).await?;
        Ok(aql_out(&body, t))
    }

    /// `GET /definition/query`: the STORED_QUERY definitions registered on the CDR.
    pub async fn stored_queries(&self) -> Result<Vec<crate::stored::Summary>, String> {
        let url = format!("{}/definition/query", self.api_root());
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        Ok(crate::stored::parse_list(&v))
    }

    /// `GET /definition/query/{name}[/{version}]`.
    pub async fn stored_query_definition(
        &self,
        name: &str,
        version: Option<&str>,
    ) -> Result<crate::stored::Definition, String> {
        let url = crate::stored::url_with(
            &format!("{}/definition/query", self.api_root()),
            name,
            version,
            urlencode,
        );
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        Ok(crate::stored::parse_definition(&v, name, version))
    }

    /// `POST /query/{name}[/{version}]` with `{ "query_parameters": { ... } }`; the same result envelope as ad-hoc AQL.
    pub async fn execute_stored_query(
        &self,
        name: &str,
        version: Option<&str>,
        params: &[(String, String)],
    ) -> Result<AqlOut, String> {
        let t = Instant::now();
        let url = crate::stored::url_with(
            &format!("{}/query", self.api_root()),
            name,
            version,
            urlencode,
        );
        let rb = self
            .req(Method::POST, &url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&crate::stored::request_body(params));
        let resp = self.send_logged(rb).await?;
        if !(200..300).contains(&resp.status) {
            return Err(format!(
                "Stored query error (HTTP {}): {}",
                resp.status, resp.body
            ));
        }
        let body: Value = serde_json::from_str(&resp.body)
            .map_err(|e| format!("Failed to parse query response: {e}"))?;
        Ok(aql_out(&body, t))
    }

    /// One page of EHRs in the requested order. Requests `limit + 1` rows to learn whether another page exists, and
    /// retries without ORDER BY if the CDR rejects it (EHRBase does), exactly like the real backend; `sort_applied`
    /// then tells the UI the order was not honored.
    pub async fn list_ehrs(
        &self,
        offset: usize,
        limit: usize,
        field: SortField,
        dir: SortDir,
    ) -> Result<EhrPage, String> {
        let fetch = limit + 1;
        let (out, sort_applied) = match self
            .aql(&search::build_list_aql(offset, fetch, field, dir))
            .await
        {
            Ok(o) => (o, true),
            Err(e) if search::is_order_by_unsupported(&e) => (
                self.aql(&search::build_list_aql_unsorted(offset, fetch))
                    .await?,
                false,
            ),
            Err(e) => return Err(e),
        };
        let mut rows: Vec<EhrRow> = out
            .rows
            .into_iter()
            .filter(|r| r.len() >= 3)
            .map(|r| EhrRow {
                id: r[0].clone(),
                created: r[1].clone(),
                system_id: r[2].clone(),
            })
            .collect();
        let has_more = rows.len() > limit;
        rows.truncate(limit);
        Ok(EhrPage {
            rows,
            has_more,
            sort_applied,
        })
    }

    // ---- search (ehr.rs: search_ehrs) --------------------------------------------------------

    /// Run an EHR search. A *partial* id prefix has no working AQL predicate, so the CDR is paged through in chunks
    /// and filtered client-side (bounded by a scan cap); everything else is one capped query.
    pub async fn search_ehrs(&self, c: &Criteria) -> Result<SearchResponse, String> {
        match search::has_partial_prefix(c) {
            Some(prefix) => self.scan_for_prefix(c, prefix).await,
            None => {
                let rows = self.search_rows(c, search::SEARCH_DISPLAY_LIMIT, 0).await?;
                // Reflects the raw result set (before the directory post-filter), so "refine your search" stays truthful.
                let limit_reached = rows.len() >= search::SEARCH_DISPLAY_LIMIT;
                let hits = match c.has_directory {
                    Some(want) => self.filter_by_directory(rows, want).await,
                    None => rows,
                };
                Ok(SearchResponse {
                    hits,
                    limit_reached,
                })
            }
        }
    }

    async fn search_rows(
        &self,
        c: &Criteria,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<SearchHit>, String> {
        let body = self
            .aql_body(&search::build_search_aql(c, limit, offset)?)
            .await?;
        Ok(parse_hits(
            body.get("rows")
                .and_then(|r| r.as_array())
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        ))
    }

    async fn scan_for_prefix(&self, c: &Criteria, prefix: &str) -> Result<SearchResponse, String> {
        let mut matches: Vec<SearchHit> = Vec::new();
        let mut offset = 0usize;
        let mut limit_reached = false;
        loop {
            let page = self.search_rows(c, search::ID_SCAN_CHUNK, offset).await?;
            let raw_len = page.len();
            let mut page_matches: Vec<SearchHit> = page
                .into_iter()
                .filter(|h| h.id.starts_with(prefix))
                .collect();
            if let Some(want) = c.has_directory {
                // Applied per page (not once at the end) so the display cap counts only genuine matches.
                page_matches = self.filter_by_directory(page_matches, want).await;
            }
            matches.extend(page_matches);
            offset += search::ID_SCAN_CHUNK;
            if matches.len() >= search::SEARCH_DISPLAY_LIMIT {
                matches.truncate(search::SEARCH_DISPLAY_LIMIT);
                limit_reached = true;
                break;
            }
            if raw_len < search::ID_SCAN_CHUNK {
                break; // the source ran out of rows: nothing further can match
            }
            if offset >= search::ID_SCAN_CAP {
                limit_reached = true;
                break;
            }
        }
        Ok(SearchResponse {
            hits: matches,
            limit_reached,
        })
    }

    /// `GET /ehr/{id}/directory`: 404/204 = none, success = has one. Any other outcome is *not* treated as "absent":
    /// the EHR is dropped from the result instead of being misclassified (same policy as the Tauri backend).
    async fn has_directory(&self, ehr_id: &str) -> Result<bool, String> {
        let url = self
            .composition_url(ehr_id, "x")
            .map(|_| format!("{}/ehr/{}/directory", self.api_root(), ehr_id))?;
        let resp = self
            .send_logged(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        match resp.status {
            404 | 204 => Ok(false),
            200..=299 => Ok(true),
            other => Err(format!("HTTP {other}")),
        }
    }

    /// One directory fetch per candidate, at most 8 at a time, keeping the original order.
    async fn filter_by_directory(&self, hits: Vec<SearchHit>, want: bool) -> Vec<SearchHit> {
        let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(8));
        let mut set = tokio::task::JoinSet::new();
        for (i, h) in hits.iter().enumerate() {
            let (this, id, sem) = (self.clone(), h.id.clone(), sem.clone());
            set.spawn(async move {
                let _permit = sem.acquire_owned().await.ok();
                (i, this.has_directory(&id).await)
            });
        }
        let mut keep = vec![false; hits.len()];
        while let Some(done) = set.join_next().await {
            if let Ok((i, Ok(has))) = done {
                keep[i] = has == want;
            }
        }
        hits.into_iter()
            .zip(keep)
            .filter_map(|(h, k)| k.then_some(h))
            .collect()
    }

    pub async fn ehr_compositions(&self, ehr_id: &str) -> Result<Vec<CompositionRow>, String> {
        // The id is interpolated into AQL, so only accept UUID characters.
        if ehr_id.is_empty() || !ehr_id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            return Err("Refusing to query: EHR id is not a UUID".to_string());
        }
        let q = format!(
            "SELECT c/uid/value, c/name/value, c/archetype_details/template_id/value, c/composer/name, c/context/start_time/value \
             FROM EHR e[ehr_id/value='{ehr_id}'] CONTAINS COMPOSITION c ORDER BY c/context/start_time/value DESC LIMIT 100"
        );
        let out = self.aql(&q).await?;
        Ok(out
            .rows
            .into_iter()
            .filter(|r| r.len() >= 5)
            .map(|r| CompositionRow {
                uid: r[0].clone(),
                name: r[1].clone(),
                template: r[2].clone(),
                composer: r[3].clone(),
                committed: r[4].clone(),
            })
            .collect())
    }

    /// Same three numbers as the Tauri dashboard: COUNT on concrete leaf paths (EHRBase rejects COUNT on whole
    /// RM objects) plus the template list length.
    pub async fn dashboard_counts(&self) -> Result<Counts, String> {
        let ehrs = self
            .aql_count("SELECT COUNT(e/ehr_id/value) FROM EHR e")
            .await?;
        let compositions = self
            .aql_count("SELECT COUNT(c/uid/value) FROM EHR e CONTAINS COMPOSITION c")
            .await?;
        let templates = self.list_templates().await?.len() as u64;
        Ok(Counts {
            ehrs,
            compositions,
            templates,
        })
    }

    async fn aql_count(&self, q: &str) -> Result<u64, String> {
        let out = self.aql(q).await?;
        let cell = out
            .rows
            .first()
            .and_then(|r| r.first())
            .ok_or_else(|| format!("COUNT query returned no rows: {q}"))?;
        parse_count(cell).ok_or_else(|| format!("COUNT query returned a non-numeric value: {cell}"))
    }

    /// Canonical JSON composition.
    pub async fn composition(&self, ehr_id: &str, uid: &str) -> Result<Value, String> {
        let url = self.composition_url(ehr_id, uid)?;
        self.send_json(
            self.req(Method::GET, &url)
                .header("Accept", "application/json"),
        )
        .await
    }

    /// FLAT composition; the media type depends on the server (same mapping as the Tauri backend).
    pub async fn composition_flat(&self, ehr_id: &str, uid: &str) -> Result<Value, String> {
        use crate::profiles::ServerType;
        let accept = match self.server_type {
            ServerType::FerroEhr | ServerType::BetterPlatform => "application/openehr.wt.flat+json",
            ServerType::Ehrbase | ServerType::Generic => "application/openehr.wt.flat.schema+json",
        };
        let url = self.composition_url(ehr_id, uid)?;
        self.send_json(self.req(Method::GET, &url).header("Accept", accept))
            .await
    }

    /// Ids end up in the URL path, so only accept what composition UIDs/EHR ids can contain.
    fn composition_url(&self, ehr_id: &str, uid: &str) -> Result<String, String> {
        let ok = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
        };
        if !ok(ehr_id) || !ok(uid) {
            return Err(
                "Refusing to request: EHR id or composition uid has unexpected characters"
                    .to_string(),
            );
        }
        Ok(format!(
            "{}/ehr/{}/composition/{}",
            self.api_root(),
            ehr_id,
            uid
        ))
    }

    pub async fn list_templates(&self) -> Result<Vec<TemplateRow>, String> {
        let url = format!("{}/definition/template/adl1.4", self.api_root());
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        let s = |item: &Value, k: &str| {
            item.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string()
        };
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|i| TemplateRow {
                        id: s(i, "template_id"),
                        concept: s(i, "concept"),
                        archetype: s(i, "archetype_id"),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    // ---- versions / writes / OPT (composition.rs, ehr.rs, template.rs) -------------------------------

    /// `GET /ehr/{ehr}/versioned_composition/{uid}/revision_history`; `uid` is the version uid cut at the first `::`.
    pub async fn composition_versions(
        &self,
        ehr_id: &str,
        composition_uid: &str,
    ) -> Result<Vec<VersionRow>, String> {
        let versioned = versioned_object_uid(composition_uid);
        // Reuses the path-character validation of the composition URL.
        self.composition_url(ehr_id, versioned)?;
        let url = format!(
            "{}/ehr/{}/versioned_composition/{}/revision_history",
            self.api_root(),
            ehr_id,
            versioned
        );
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        Ok(parse_versions(&v))
    }

    /// `GET /ehr/{ehr}/ehr_status`; a 404 means "no status" (`None`), like the Tauri `get_ehr_status`.
    pub async fn ehr_status(&self, ehr_id: &str) -> Result<Option<Value>, String> {
        self.ehr_status_at(ehr_id, None).await
    }

    /// `GET /ehr/{ehr}/ehr_status/{version_uid}` (a historical version) or, with `None`, the latest.
    pub async fn ehr_status_at(
        &self,
        ehr_id: &str,
        version_uid: Option<&str>,
    ) -> Result<Option<Value>, String> {
        // Reuses the path-character validation of the composition URL.
        self.composition_url(ehr_id, version_uid.unwrap_or("x"))?;
        let url = match version_uid {
            Some(v) => format!("{}/ehr/{}/ehr_status/{}", self.api_root(), ehr_id, v),
            None => format!("{}/ehr/{}/ehr_status", self.api_root(), ehr_id),
        };
        let resp = self
            .send_logged(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        if resp.status == 404 {
            return Ok(None);
        }
        if !(200..300).contains(&resp.status) {
            return Err(http_error(resp.status, &resp.body));
        }
        serde_json::from_str(&resp.body)
            .map(Some)
            .map_err(|e| format!("Failed to parse EHR_STATUS: {e}"))
    }

    // ---- DIRECTORY ------------------------------------------------------------------------------------

    fn directory_url(&self, ehr_id: &str) -> Result<String, String> {
        // Reuses the path-character validation of the composition URL.
        self.composition_url(ehr_id, "x")?;
        Ok(format!("{}/ehr/{}/directory", self.api_root(), ehr_id))
    }

    /// `GET /ehr/{ehr}/directory`; a 404 means "no directory" (`None`).
    pub async fn directory(&self, ehr_id: &str) -> Result<Option<Value>, String> {
        let url = self.directory_url(ehr_id)?;
        let resp = self
            .send_logged(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        if resp.status == 404 {
            return Ok(None);
        }
        if !(200..300).contains(&resp.status) {
            return Err(http_error(resp.status, &resp.body));
        }
        serde_json::from_str(&resp.body)
            .map(Some)
            .map_err(|e| format!("Failed to parse directory: {e}"))
    }

    /// `POST` the FOLDER tree, then re-read it: servers differ in whether the POST answers with a body at all, so the GET is the one
    /// path that always yields the stored representation (with its assigned `uid`).
    pub async fn create_directory(&self, ehr_id: &str, folder: &Value) -> Result<Value, String> {
        let url = self.directory_url(ehr_id)?;
        self.send_ok(
            self.req(Method::POST, &url)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .json(folder),
        )
        .await?;
        self.directory(ehr_id)
            .await?
            .ok_or_else(|| "Directory was created but could not be re-fetched".to_string())
    }

    /// `PUT` the FOLDER tree with the version on screen as `If-Match` (a changed directory is rejected, not overwritten), then re-read it.
    pub async fn update_directory(
        &self,
        ehr_id: &str,
        folder: &Value,
        preceding_version_uid: &str,
    ) -> Result<Value, String> {
        let url = self.directory_url(ehr_id)?;
        let rb = self
            .req(Method::PUT, &url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("If-Match", preceding_version_uid)
            .json(folder);
        self.send_ok(rb).await?;
        self.directory(ehr_id)
            .await?
            .ok_or_else(|| "Directory was updated but could not be re-fetched".to_string())
    }

    /// `DELETE /ehr/{ehr}/directory?version_uid=…` (the DIRECTORY has no per-version path to address instead).
    pub async fn delete_directory(
        &self,
        ehr_id: &str,
        preceding_version_uid: &str,
    ) -> Result<String, String> {
        let url = format!(
            "{}?version_uid={}",
            self.directory_url(ehr_id)?,
            urlencode(preceding_version_uid)
        );
        self.send_ok(self.req(Method::DELETE, &url)).await?;
        Ok(format!("Directory for EHR {ehr_id} deleted"))
    }

    /// Like the Tauri `update_ehr_status`: read the current EHR_STATUS, change the flags / subject and `PUT` it back with its
    /// `uid` as `If-Match` (a concurrent change makes the server answer 412/409 instead of being overwritten). Returns the
    /// EHR id with the status as stored afterwards.
    pub async fn update_ehr_status(
        &self,
        ehr_id: &str,
        queryable: bool,
        modifiable: bool,
        namespace: &str,
        subject_id: &str,
    ) -> Result<(String, Value), String> {
        let current = self
            .ehr_status(ehr_id)
            .await?
            .ok_or("The server has no EHR_STATUS for this EHR")?;
        let uid = crate::status_edit::version_uid(&current)
            .ok_or("Version UID not found in current status")?
            .to_string();
        let body = crate::status_edit::updated_status(
            &current, queryable, modifiable, namespace, subject_id,
        )?;
        let url = format!("{}/ehr/{}/ehr_status", self.api_root(), ehr_id);
        let rb = self
            .req(Method::PUT, &url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("If-Match", uid)
            .json(&body);
        self.send_ok(rb).await?;
        let stored = self.ehr_status(ehr_id).await?.unwrap_or(body);
        Ok((ehr_id.to_string(), stored))
    }

    /// The root vendor endpoints hang off: `base_url`, minus the default openEHR path when the prefix is empty (like the Tauri `server_root`).
    fn server_root(&self) -> String {
        if self.api_prefix.trim_matches('/').is_empty() {
            self.base_url
                .strip_suffix("/rest/openehr/v1")
                .unwrap_or(&self.base_url)
                .to_string()
        } else {
            self.base_url.clone()
        }
    }

    /// An example composition for a template as the raw response body (`format` one of `EXAMPLE_FORMATS`, `detail_level` one of
    /// `EXAMPLE_DETAIL_LEVELS`). Like the Tauri `get_template_example`: Better doesn't implement the standard endpoint, so a 404 there
    /// falls back to its own.
    pub async fn template_example(
        &self,
        template_id: &str,
        format: &str,
        detail_level: &str,
    ) -> Result<String, String> {
        if !EXAMPLE_FORMATS.contains(&format) {
            return Err(format!("Unsupported example format: {format}"));
        }
        if !EXAMPLE_DETAIL_LEVELS.contains(&detail_level) {
            return Err(format!("Unsupported detail level: {detail_level}"));
        }
        let accept = example_accept(format, self.server_type);
        let url = standard_example_url(&self.api_root(), template_id, format, detail_level);
        let mut resp = self
            .send_logged(self.req(Method::GET, &url).header("Accept", accept))
            .await?;
        if resp.status == 404 && self.server_type == crate::profiles::ServerType::BetterPlatform {
            let url = better_example_url(&self.server_root(), template_id, format);
            resp = self
                .send_logged(self.req(Method::GET, &url).header("Accept", accept))
                .await?;
        }
        if !(200..300).contains(&resp.status) {
            let said: String = resp.body.trim().chars().take(500).collect();
            return Err(if said.is_empty() {
                format!("Server returned HTTP {}", resp.status)
            } else {
                format!("Server returned HTTP {}: {}", resp.status, said)
            });
        }
        Ok(resp.body)
    }

    /// Better Platform's own template API (`{server root}/rest/v1/template…`); `None` elsewhere: the openEHR REST API has no template
    /// tags (ADR-0030). Based on the Better 5.x spec, like the Tauri backend: not verified against a live server.
    fn better_template_url(&self, suffix: &str) -> Option<String> {
        (self.server_type == crate::profiles::ServerType::BetterPlatform)
            .then(|| format!("{}/rest/v1/template{}", self.server_root(), suffix))
    }

    fn tag_filter_url(&self, tags: &[String]) -> Option<String> {
        let query = tags
            .iter()
            .map(|t| format!("tags={}", urlencode(t)))
            .collect::<Vec<_>>()
            .join("&");
        self.better_template_url(&format!("?{query}"))
    }

    fn template_tags_url(&self, template_id: &str) -> Option<String> {
        self.better_template_url(&format!("/tags?templateId={}", urlencode(template_id)))
    }

    pub fn supports_template_tags(&self) -> bool {
        self.better_template_url("").is_some()
    }

    async fn fetch_better_templates(&self, url: &str) -> Result<Vec<Value>, String> {
        let resp = self
            .send_logged(
                self.req(Method::GET, url)
                    .header("Accept", "application/json"),
            )
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(format!(
                "Server returned HTTP {}: {}",
                resp.status, resp.body
            ));
        }
        parse_better_templates(resp.status, &resp.body)
    }

    /// IDs of the templates matching the tag criteria (each criterion is its own `tags=` parameter, ANDed by the server).
    pub async fn template_ids_by_tags(&self, tags: &[String]) -> Result<Vec<String>, String> {
        let url = self
            .tag_filter_url(tags)
            .ok_or("Template tags are not supported for this server type")?;
        Ok(better_template_ids(
            &self.fetch_better_templates(&url).await?,
        ))
    }

    /// Tags of one template (name to values).
    pub async fn template_tags(
        &self,
        template_id: &str,
    ) -> Result<std::collections::BTreeMap<String, Vec<String>>, String> {
        let url = self
            .template_tags_url(template_id)
            .ok_or("Template tags are not supported for this server type")?;
        Ok(first_template_tags(
            &self.fetch_better_templates(&url).await?,
        ))
    }

    // ---- template delete / retire (vendor admin APIs, ADR-0030) --------------------------------------

    fn admin_or_normal(&self) -> Auth {
        self.admin_auth.clone().unwrap_or_else(|| self.auth.clone())
    }

    /// Where, and with which credentials, to delete a template; `None` for server types with no known delete route
    /// (same table as the Tauri `delete_target`: EHRBase `/rest/admin/template`, FerroEHR under the API root, Better `/admin/rest/v1/templates`).
    fn template_delete_target(&self, template_id: &str) -> Option<(String, Auth)> {
        use crate::profiles::ServerType;
        let id = urlencode(template_id);
        match self.server_type {
            ServerType::Ehrbase => Some((
                format!(
                    "{}/rest/admin/template/{}",
                    self.server_root().trim_end_matches('/'),
                    id
                ),
                self.admin_or_normal(),
            )),
            ServerType::FerroEhr => Some((
                format!(
                    "{}/admin/template/{}",
                    self.api_root().trim_end_matches('/'),
                    id
                ),
                self.admin_or_normal(),
            )),
            ServerType::BetterPlatform => Some((
                format!(
                    "{}/admin/rest/v1/templates/{}",
                    self.server_root().trim_end_matches('/'),
                    id
                ),
                self.admin_or_normal(),
            )),
            ServerType::Generic => None,
        }
    }

    /// Better Platform only: `PUT {server root}/admin/rest/v1/templates/{id}/{retire|unretire}`.
    fn template_retire_target(&self, template_id: &str, action: &str) -> Option<(String, Auth)> {
        (self.server_type == crate::profiles::ServerType::BetterPlatform).then(|| {
            (
                format!(
                    "{}/admin/rest/v1/templates/{}/{}",
                    self.server_root().trim_end_matches('/'),
                    urlencode(template_id),
                    action
                ),
                self.admin_or_normal(),
            )
        })
    }

    pub fn can_delete_templates(&self) -> bool {
        self.template_delete_target("x").is_some()
    }

    pub fn can_retire_templates(&self) -> bool {
        self.template_retire_target("x", "retire").is_some()
    }

    /// Permanently delete a template through the vendor admin API.
    pub async fn delete_template(&self, template_id: &str) -> Result<String, String> {
        let (url, auth) = self
            .template_delete_target(template_id)
            .ok_or("Deleting templates is not supported for this server type")?;
        if let (Some(e), true) = (&self.admin_error, self.needs_admin_auth()) {
            return Err(format!(
                "Cannot delete: the admin credentials could not be read ({e})"
            ));
        }
        let resp = self
            .send_logged(self.req_with(Method::DELETE, &url, &auth))
            .await?;
        if (200..300).contains(&resp.status) {
            Ok(format!("Template {template_id} deleted"))
        } else {
            Err(delete_template_error(resp.status, &resp.body))
        }
    }

    pub fn set_server_type(&mut self, t: crate::profiles::ServerType) {
        self.server_type = t;
    }

    pub fn server_type(&self) -> crate::profiles::ServerType {
        self.server_type
    }

    /// Upload an OPT (`POST /definition/template/adl1.4`, `application/xml`). With `overwrite` the existing template is replaced
    /// through EHRBase's admin `PUT /rest/admin/template/{id}` instead (no other server type has a verified way; ADR-0030).
    pub async fn upload_template(
        &self,
        opt_xml: String,
        overwrite: bool,
    ) -> Result<String, String> {
        use crate::profiles::ServerType;
        let rb = if overwrite {
            let id = crate::template_upload::template_id(&opt_xml)
                .ok_or("Could not find a template ID in the OPT file")?;
            if self.server_type != ServerType::Ehrbase {
                return Err(
                    "Overwriting an existing template is not supported for this server type".into(),
                );
            }
            if let (Some(e), true) = (&self.admin_error, self.needs_admin_auth()) {
                return Err(format!(
                    "Cannot overwrite: the admin credentials could not be read ({e})"
                ));
            }
            let url = format!(
                "{}/rest/admin/template/{}",
                self.server_root().trim_end_matches('/'),
                urlencode(&id)
            );
            self.req_with(Method::PUT, &url, &self.admin_or_normal())
        } else {
            self.req(
                Method::POST,
                &format!("{}/definition/template/adl1.4", self.api_root()),
            )
        };
        let resp = self
            .send_logged(rb.header("Content-Type", "application/xml").body(opt_xml))
            .await?;
        let verb = if overwrite { "overwritten" } else { "uploaded" };
        match (resp.status, overwrite) {
            (200..=299, _) => Ok(format!(
                "Template {verb} successfully (HTTP {})",
                resp.status
            )),
            (s, true) => Err(crate::template_upload::overwrite_error(s, &resp.body)),
            (s, false) => Err(format!("Upload failed (HTTP {s}): {}", resp.body)),
        }
    }

    /// Retire (`unretire = false`) or unretire a template (Better Platform).
    pub async fn set_template_retired(
        &self,
        template_id: &str,
        unretire: bool,
    ) -> Result<String, String> {
        let action = if unretire { "unretire" } else { "retire" };
        let (url, auth) = self
            .template_retire_target(template_id, action)
            .ok_or_else(|| format!("Cannot {action} templates on this server type"))?;
        let resp = self
            .send_logged(self.req_with(Method::PUT, &url, &auth))
            .await?;
        if (200..300).contains(&resp.status) {
            Ok(format!("Template {template_id} {action}d"))
        } else {
            Err(retire_template_error(unretire, resp.status, &resp.body))
        }
    }

    /// Better Platform's own composition API (`meta`/`restore`), outside the openEHR root; `None` for every other server type
    /// (the openEHR REST API has no restore operation, ADR-0030). Based on the Better 5.x spec, like the Tauri backend: not verified live.
    fn better_composition_url(&self, uid: &str, action: &str) -> Option<String> {
        (self.server_type == crate::profiles::ServerType::BetterPlatform).then(|| {
            format!(
                "{}/rest/v1/composition/{}/{}",
                self.server_root(),
                uid,
                action
            )
        })
    }

    /// Better Platform only (`None` elsewhere): is the composition deleted / is `composition_uid` the latest version?
    pub async fn composition_state(
        &self,
        composition_uid: &str,
    ) -> Result<Option<CompositionState>, String> {
        let versioned = versioned_object_uid(composition_uid);
        self.composition_url("x", versioned)?;
        let Some(url) = self.better_composition_url(versioned, "meta") else {
            return Ok(None);
        };
        let resp = self
            .send_logged(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(http_error(resp.status, &resp.body));
        }
        parse_composition_state(composition_uid, &resp.body).map(Some)
    }

    /// Undo a delete by committing a new version (`composition_uid` = the latest, deleted version). Returns the new version uid.
    pub async fn restore_composition(&self, composition_uid: &str) -> Result<String, String> {
        self.composition_url("x", composition_uid)?;
        let url = self
            .better_composition_url(composition_uid, "restore")
            .ok_or("Restoring a composition is not supported for this server type")?;
        let resp = self
            .send_logged(
                self.req(Method::PUT, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(http_error(resp.status, &resp.body));
        }
        parse_restored_uid(&resp.body)
    }

    /// `GET /ehr/{ehr}/versioned_ehr_status/revision_history` (same shape as a composition's).
    pub async fn ehr_status_versions(&self, ehr_id: &str) -> Result<Vec<VersionRow>, String> {
        self.composition_url(ehr_id, "x")?;
        let url = format!(
            "{}/ehr/{}/versioned_ehr_status/revision_history",
            self.api_root(),
            ehr_id
        );
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        Ok(parse_versions(&v))
    }

    // ---- contributions (reconstructed from revision histories, see `contributions.rs`) ---------------

    /// `GET /ehr/{ehr}/versioned_directory/revision_history` (a CDR without a directory answers 404).
    pub async fn directory_versions(&self, ehr_id: &str) -> Result<Vec<VersionRow>, String> {
        self.composition_url(ehr_id, "x")?;
        let url = format!(
            "{}/ehr/{}/versioned_directory/revision_history",
            self.api_root(),
            ehr_id
        );
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        Ok(parse_versions(&v))
    }

    /// The CONTRIBUTION a version was committed in: `GET …/version/{uid}` and its `contribution.id.value` (`None` = not reported).
    pub async fn version_contribution(
        &self,
        ehr_id: &str,
        source: crate::contributions::Source,
        version_id: &str,
    ) -> Result<Option<String>, String> {
        use crate::contributions::Source;
        self.composition_url(ehr_id, version_id)?;
        let root = self.api_root();
        let url = match source {
            Source::EhrStatus => {
                format!("{root}/ehr/{ehr_id}/versioned_ehr_status/version/{version_id}")
            }
            Source::Directory => {
                format!("{root}/ehr/{ehr_id}/versioned_directory/version/{version_id}")
            }
            Source::Composition => format!(
                "{root}/ehr/{ehr_id}/versioned_composition/{}/version/{version_id}",
                versioned_object_uid(version_id)
            ),
        };
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        Ok(crate::contributions::version_contribution_uid(&v))
    }

    /// `GET /ehr/{ehr}/contribution/{uid}`.
    pub async fn contribution(
        &self,
        ehr_id: &str,
        uid: &str,
    ) -> Result<crate::contributions::Detail, String> {
        self.composition_url(ehr_id, uid)?;
        let url = format!("{}/ehr/{}/contribution/{}", self.api_root(), ehr_id, uid);
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/json"),
            )
            .await?;
        Ok(crate::contributions::parse_contribution(&v))
    }

    /// Rebuilds the EHR's contribution list. Each revision history is fetched on its own (one failing only costs its own
    /// versions, reported in `warning`); versions are resolved to their contribution at most `RESOLVE_CONCURRENCY` at a time.
    /// `compositions` = (composition uid, label to show).
    pub async fn contributions(
        &self,
        ehr_id: &str,
        compositions: Vec<(String, String)>,
    ) -> Result<ContributionsLoad, String> {
        use crate::contributions::{Component, Source, Sourced};
        const RESOLVE_CONCURRENCY: usize = 8;
        type History = tokio::task::JoinHandle<Result<Vec<VersionRow>, String>>;
        let mut sources: Vec<(String, Source, Option<String>, History)> = Vec::new();
        let (me, id) = (self.clone(), ehr_id.to_string());
        sources.push((
            "EHR_STATUS".into(),
            Source::EhrStatus,
            None,
            tokio::spawn(async move { me.ehr_status_versions(&id).await }),
        ));
        let (me, id) = (self.clone(), ehr_id.to_string());
        sources.push((
            "DIRECTORY".into(),
            Source::Directory,
            None,
            tokio::spawn(async move { me.directory_versions(&id).await }),
        ));
        for (uid, label) in compositions {
            let (me, id) = (self.clone(), ehr_id.to_string());
            sources.push((
                format!("Composition: {label}"),
                Source::Composition,
                Some(label),
                tokio::spawn(async move { me.composition_versions(&id, &uid).await }),
            ));
        }
        let total = sources.len();
        let mut versions: Vec<Sourced> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        for (label, source, detail, handle) in sources {
            match handle.await.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(rows) => versions.extend(rows.into_iter().map(|r| Sourced {
                    component: Component {
                        source,
                        detail: detail.clone(),
                        version_id: r.version_id,
                    },
                    change_type: r.change_type,
                    committer: r.committer,
                    time_committed: r.time_committed,
                })),
                Err(_) => failed.push(label),
            }
        }
        if failed.len() == total {
            return Err("Failed to load revision history for this EHR.".to_string());
        }
        let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(RESOLVE_CONCURRENCY));
        let tasks: Vec<_> = versions
            .iter()
            .map(|sv| {
                let (me, gate, id, c) = (
                    self.clone(),
                    gate.clone(),
                    ehr_id.to_string(),
                    sv.component.clone(),
                );
                tokio::spawn(async move {
                    let _permit = gate.acquire().await.ok()?;
                    me.version_contribution(&id, c.source, &c.version_id)
                        .await
                        .ok()
                        .flatten()
                })
            })
            .collect();
        let mut entries = Vec::with_capacity(versions.len());
        for (sv, task) in versions.into_iter().zip(tasks) {
            entries.push((sv, task.await.ok().flatten()));
        }
        let unresolved = entries.iter().filter(|(_, u)| u.is_none()).count();
        let mut warnings = Vec::new();
        if !failed.is_empty() {
            warnings.push(format!(
                "Some sources failed to load and are missing from this list: {}.",
                failed.join(", ")
            ));
        }
        if unresolved > 0 {
            warnings.push(format!("{unresolved} version(s) could not be matched to a contribution and are shown individually."));
        }
        Ok(ContributionsLoad {
            rows: crate::contributions::group(entries),
            warning: (!warnings.is_empty()).then(|| warnings.join(" ")),
        })
    }

    /// `POST /ehr/{ehr}/composition?templateId=…` with a FLAT document (the template is named in the query and, as the openEHR REST
    /// spec requires for Simplified Format, in a header). Returns the new composition uid.
    pub async fn create_composition(
        &self,
        ehr_id: &str,
        template_id: &str,
        flat: &Value,
    ) -> Result<String, String> {
        let url = format!(
            "{}?templateId={}",
            self.composition_collection_url(ehr_id)?,
            urlencode(template_id)
        );
        self.commit(self.flat_request(Method::POST, &url, template_id, flat))
            .await
    }

    /// `PUT /ehr/{ehr}/composition/{versioned uid}` with the version on screen, quoted, as `If-Match`. Returns the new version uid.
    pub async fn update_composition(
        &self,
        ehr_id: &str,
        uid: &str,
        template_id: &str,
        flat: &Value,
    ) -> Result<String, String> {
        let url = self.composition_url(ehr_id, crate::comp_edit::versioned_object_uid(uid))?;
        let rb = self
            .flat_request(Method::PUT, &url, template_id, flat)
            .header("If-Match", format!("\"{uid}\""));
        self.commit(rb).await
    }

    /// A FLAT commit request: the vendor's media type and template-id header, JSON accepted back.
    fn flat_request(
        &self,
        method: Method,
        url: &str,
        template_id: &str,
        flat: &Value,
    ) -> reqwest::RequestBuilder {
        self.req(method, url)
            .header(
                "Content-Type",
                crate::comp_edit::flat_content_type(self.server_type),
            )
            .header("Accept", "application/json")
            .header(
                crate::comp_edit::template_id_header(self.server_type),
                template_id,
            )
            .json(flat)
    }

    fn composition_collection_url(&self, ehr_id: &str) -> Result<String, String> {
        // Reuses the path-character validation of the composition URL.
        self.composition_url(ehr_id, "x")?;
        Ok(format!("{}/ehr/{}/composition", self.api_root(), ehr_id))
    }

    async fn commit(&self, rb: reqwest::RequestBuilder) -> Result<String, String> {
        let resp = self.send_logged(rb).await?;
        if !(200..300).contains(&resp.status) {
            return Err(http_error(resp.status, &resp.body));
        }
        crate::comp_edit::committed_uid(resp.location.as_deref(), &resp.body)
    }

    /// `DELETE /ehr/{ehr}/composition/{uid}` with the uid exactly as listed (like the Tauri backend).
    pub async fn delete_composition(&self, ehr_id: &str, uid: &str) -> Result<String, String> {
        let url = self.composition_url(ehr_id, uid)?;
        self.send_ok(self.req(Method::DELETE, &url)).await?;
        Ok(format!("Composition {uid} deleted successfully"))
    }

    /// `POST /ehr`; EHRBase answers 201 with an empty body and a `Location` header holding the new id.
    pub async fn create_ehr(&self, req: &CreateEhr) -> Result<String, String> {
        if let Some(id) = req.ehr_id.as_deref() {
            if !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') || id.is_empty() {
                return Err("The custom EHR id must be a UUID".to_string());
            }
        }
        // A caller-chosen id is created with `PUT /ehr/{id}` and a plain EHR_STATUS body; `POST /ehr` lets the server pick the id.
        if let Some(id) = req.ehr_id.as_deref().filter(|s| !s.is_empty()) {
            let url = format!("{}/ehr/{}", self.api_root(), id);
            let rb = self
                .req(Method::PUT, &url)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .json(&build_create_ehr_body(req));
            self.send_ok(rb).await?;
            return Ok(id.to_string());
        }
        let url = format!("{}/ehr", self.api_root());
        let rb = self
            .req(Method::POST, &url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&build_create_ehr_body(req));
        let resp = self.send_ok_with_headers(rb).await?;
        resp.location
            .and_then(|l| {
                l.trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .map(str::to_string)
            })
            .filter(|id| !id.is_empty())
            .ok_or_else(|| "Location header not found in response".to_string())
    }

    /// The openEHR REST API has no EHR delete: EHRBase and FerroEHR expose admin APIs (with the admin credentials when
    /// the profile has them), anything else is tried on the standard path. Same routing as `delete_ehr` in Tauri.
    pub async fn delete_ehr(&self, ehr_id: &str) -> Result<String, String> {
        if ehr_id.is_empty() || !ehr_id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            return Err("Refusing to delete: EHR id is not a UUID".to_string());
        }
        if let (Some(e), true) = (&self.admin_error, self.needs_admin_auth()) {
            return Err(format!(
                "Cannot delete: the admin credentials could not be read ({e})"
            ));
        }
        let (url, auth) = self.delete_ehr_target(ehr_id);
        self.send_ok(self.req_with(Method::DELETE, &url, &auth))
            .await?;
        Ok(format!("EHR {ehr_id} deleted successfully"))
    }

    fn needs_admin_auth(&self) -> bool {
        use crate::profiles::ServerType;
        matches!(self.server_type, ServerType::Ehrbase | ServerType::FerroEhr)
    }

    fn delete_ehr_target(&self, ehr_id: &str) -> (String, Auth) {
        use crate::profiles::ServerType;
        let admin = || self.admin_auth.clone().unwrap_or_else(|| self.auth.clone());
        match self.server_type {
            // EHRBase mounts its admin API beside, not under, the openEHR REST root.
            ServerType::Ehrbase => (
                format!("{}/rest/admin/ehr/{}", self.base_url, ehr_id),
                admin(),
            ),
            ServerType::FerroEhr => (format!("{}/admin/ehr/{}", self.api_root(), ehr_id), admin()),
            _ => (
                format!("{}/ehr/{}", self.api_root(), ehr_id),
                self.auth.clone(),
            ),
        }
    }

    /// The OPT 1.4 XML of a template.
    pub async fn template_opt(&self, template_id: &str) -> Result<String, String> {
        let url = format!(
            "{}/definition/template/adl1.4/{}",
            self.api_root(),
            urlencode(template_id)
        );
        let Logged { status, body, .. } = self
            .send_logged(
                self.req(Method::GET, &url)
                    .header("Accept", "application/xml"),
            )
            .await?;
        if !(200..300).contains(&status) {
            return Err(http_error(status, &body));
        }
        Ok(body)
    }

    /// Send, treat any non-2xx as an error (same wording as the Tauri backend), discard the body.
    async fn send_ok(&self, rb: reqwest::RequestBuilder) -> Result<(), String> {
        self.send_ok_with_headers(rb).await.map(|_| ())
    }

    async fn send_ok_with_headers(&self, rb: reqwest::RequestBuilder) -> Result<Ok2xx, String> {
        let resp = self.send_logged(rb).await?;
        if !(200..300).contains(&resp.status) {
            return Err(http_error(resp.status, &resp.body));
        }
        Ok(Ok2xx {
            location: resp.location,
        })
    }

    /// Flattened Web Template tree (depth-first), capped to keep the PoC responsive on huge templates.
    pub async fn web_template(&self, template_id: &str) -> Result<Vec<TreeRow>, String> {
        let root = self.web_template_tree(template_id).await?;
        let mut out = Vec::new();
        flatten(&root, 0, &mut out);
        Ok(out)
    }

    /// The root node of a Web Template (`tree`, or the document itself when the server answers the tree directly).
    pub async fn web_template_tree(&self, template_id: &str) -> Result<Value, String> {
        let url = format!(
            "{}/definition/template/adl1.4/{}",
            self.api_root(),
            urlencode(template_id)
        );
        let v = self
            .send_json(
                self.req(Method::GET, &url)
                    .header("Accept", "application/openehr.wt+json"),
            )
            .await?;
        Ok(v.get("tree").cloned().unwrap_or(v))
    }
}

fn flatten(node: &Value, depth: u8, out: &mut Vec<TreeRow>) {
    const MAX_ROWS: usize = 5000;
    if out.len() >= MAX_ROWS || depth > 12 {
        return;
    }
    let s = |k: &str| {
        node.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let name = if s("name").is_empty() {
        s("id")
    } else {
        s("name")
    };
    out.push(TreeRow {
        depth,
        label: name,
        rm_type: s("rmType"),
        path: s("aqlPath"),
    });
    if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
        for c in children {
            flatten(c, depth + 1, out);
        }
    }
}

fn parse_hits(rows: &[Value]) -> Vec<SearchHit> {
    rows.iter()
        .filter_map(|row| {
            let arr = row.as_array()?;
            let text = |i: usize| arr.get(i).and_then(|v| v.as_str()).map(String::from);
            Some(SearchHit {
                id: text(0)?,
                created: text(1).unwrap_or_default(),
                subject_id: text(2),
                system_id: text(6),
            })
        })
        .collect()
}

/// COUNT() comes back as an integer, a float (3.0) or a numeric string depending on the CDR.
fn parse_count(v: &str) -> Option<u64> {
    v.parse::<u64>().ok().or_else(|| {
        v.parse::<f64>()
            .ok()
            .filter(|f| *f >= 0.0)
            .map(|f| f as u64)
    })
}

/// The `{ columns, rows }` envelope shared by ad-hoc and stored query results.
fn aql_out(body: &Value, t: Instant) -> AqlOut {
    let columns = body
        .get("columns")
        .and_then(|c| c.as_array())
        .map(|a| {
            a.iter()
                .map(|c| {
                    c.get("name")
                        .and_then(|n| n.as_str())
                        .or_else(|| c.get("path").and_then(|n| n.as_str()))
                        .unwrap_or("?")
                        .to_string()
                })
                .collect()
        })
        .unwrap_or_default();
    let rows = body
        .get("rows")
        .and_then(|r| r.as_array())
        .map(|a| {
            a.iter()
                .map(|row| {
                    row.as_array()
                        .map(|cells| cells.iter().map(cell_to_string).collect())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    AqlOut {
        columns,
        rows,
        server_ms: Some(t.elapsed().as_secs_f64() * 1000.0),
    }
}

fn cell_to_string(v: &Value) -> String {
    match v {
        Value::Null => "—".to_string(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        // Nested values keep their full JSON (exports need it); the grid clips long cells with an ellipsis.
        other => other.to_string(),
    }
}

pub(crate) fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_urls_and_accept_follow_the_tauri_rules() {
        use crate::profiles::ServerType::*;
        assert_eq!(standard_example_url("http://h/rest/openehr/v1", "IDCR - List.v1", "FLAT", "medium"), "http://h/rest/openehr/v1/definition/template/adl1.4/IDCR%20-%20List.v1/example?format=FLAT&detail_level=medium");
        assert_eq!(
            better_example_url("http://h", "t", "XML"),
            "http://h/rest/v1/template/t/example?format=XML&exampleFilter=INPUT"
        );
        assert_eq!(example_accept("XML", Ehrbase), "application/xml");
        assert_eq!(
            example_accept("STRUCTURED", Ehrbase),
            "application/openehr.wt.structured+json"
        );
        assert_eq!(
            example_accept("FLAT", FerroEhr),
            "application/openehr.wt.flat+json"
        );
        assert_eq!(example_accept("FLAT", Ehrbase), "application/json");
        assert_eq!(example_accept("JSON", FerroEhr), "application/json");
    }

    #[test]
    fn tag_filter_splits_criteria_like_the_vue_helper() {
        assert_eq!(
            parse_tag_filter("ward:icu|ward:er & wound"),
            vec!["ward:icu|ward:er", "wound"]
        );
        assert_eq!(
            parse_tag_filter(" a:b c |  & & x "),
            vec!["a:b c", "x"],
            "values may contain spaces; empties are dropped"
        );
        assert!(parse_tag_filter("  &| ").is_empty());
    }

    #[test]
    fn better_template_answers_parse() {
        assert_eq!(
            parse_better_templates(204, "").unwrap(),
            Vec::<Value>::new()
        );
        assert!(parse_better_templates(200, "{}").is_err());
        let t = parse_better_templates(200, r#"{"templates":[{"templateId":"a.v1","tags":{"ward":["icu","er"],"x":[]}},{"templateId":"b.v1"}]}"#).unwrap();
        assert_eq!(better_template_ids(&t), vec!["a.v1", "b.v1"]);
        let tags = first_template_tags(&t);
        assert_eq!(
            tags.get("ward").unwrap(),
            &vec!["icu".to_string(), "er".to_string()]
        );
        assert!(tags["x"].is_empty());
        assert!(first_template_tags(&[]).is_empty());
    }

    #[test]
    fn template_tag_urls_are_better_only_and_encoded() {
        let mut p = Profile::new("http://h/cdr", None, Auth::None);
        assert!(p.tag_filter_url(&["a".into()]).is_none() && !p.supports_template_tags());
        p.server_type = crate::profiles::ServerType::BetterPlatform;
        assert_eq!(
            p.tag_filter_url(&["ward:icu|ward:er".into(), "wound".into()])
                .unwrap(),
            "http://h/cdr/rest/v1/template?tags=ward%3Aicu%7Cward%3Aer&tags=wound"
        );
        assert_eq!(
            p.template_tags_url("IDCR - List.v1").unwrap(),
            "http://h/cdr/rest/v1/template/tags?templateId=IDCR%20-%20List.v1"
        );
    }

    #[test]
    fn template_lifecycle_routing_follows_server_type() {
        use crate::profiles::ServerType;
        let mut p = Profile::new("http://h/ehrbase", None, Auth::None);
        p.admin_auth = Some(Auth::Bearer("adm".into()));
        p.server_type = ServerType::Generic;
        assert!(
            p.template_delete_target("t").is_none()
                && !p.can_delete_templates()
                && !p.can_retire_templates()
        );
        p.server_type = ServerType::Ehrbase;
        let (url, auth) = p.template_delete_target("IDCR - List.v1").unwrap();
        assert_eq!(
            url,
            "http://h/ehrbase/rest/admin/template/IDCR%20-%20List.v1"
        );
        assert!(
            matches!(auth, Auth::Bearer(t) if t == "adm"),
            "admin credentials are used"
        );
        assert!(
            p.can_delete_templates() && !p.can_retire_templates(),
            "retire is Better only"
        );
        p.server_type = ServerType::FerroEhr;
        assert_eq!(
            p.template_delete_target("t").unwrap().0,
            "http://h/ehrbase/rest/openehr/v1/admin/template/t"
        );
        p.server_type = ServerType::BetterPlatform;
        assert_eq!(
            p.template_delete_target("t").unwrap().0,
            "http://h/ehrbase/admin/rest/v1/templates/t"
        );
        assert_eq!(
            p.template_retire_target("t", "unretire").unwrap().0,
            "http://h/ehrbase/admin/rest/v1/templates/t/unretire"
        );
    }

    #[test]
    fn template_lifecycle_errors_use_the_tauri_wording() {
        assert_eq!(delete_template_error(409, ""), "Delete failed (HTTP 409): the template is still used by at least one composition, so it can't be deleted");
        assert!(delete_template_error(403, " denied ").ends_with("Server said: denied"));
        assert_eq!(
            delete_template_error(500, "boom"),
            "Delete failed (HTTP 500): boom"
        );
        assert_eq!(
            retire_template_error(true, 409, ""),
            "Unretire failed (HTTP 409): the template is not retired"
        );
        assert!(
            retire_template_error(false, 401, "").contains("retiring uses the admin credentials")
        );
    }

    fn parses_composition_state() {
        let body = r#"{"compositionUid":"c1::sys::3","deleted":true}"#;
        let s = parse_composition_state("c1::sys::3", body).unwrap();
        assert_eq!(
            s,
            CompositionState {
                deleted: true,
                is_latest: true,
                latest_uid: "c1::sys::3".into()
            }
        );
        assert!(
            !parse_composition_state("c1::sys::2", body)
                .unwrap()
                .is_latest
        );
        assert!(
            parse_composition_state("c1", body).unwrap().is_latest,
            "a bare uid stands for the latest"
        );
        assert!(parse_composition_state("c1", r#"{"deleted":true}"#).is_err());
        assert!(parse_composition_state("c1", r#"{"compositionUid":"x"}"#).is_err());
        assert_eq!(
            parse_restored_uid(r#"{"compositionUid":"c1::sys::4"}"#).unwrap(),
            "c1::sys::4"
        );
        assert!(parse_restored_uid("{}").is_err());
    }

    #[test]
    fn better_composition_urls_only_for_better_platform() {
        let mut p = Profile::new("http://h/ehrbase", None, Auth::None);
        assert_eq!(p.better_composition_url("c1", "meta"), None);
        p.server_type = crate::profiles::ServerType::BetterPlatform;
        assert_eq!(
            p.better_composition_url("c1", "meta").as_deref(),
            Some("http://h/ehrbase/rest/v1/composition/c1/meta")
        );
        // An empty prefix means base_url is the openEHR root: vendor endpoints hang off the server root above it.
        let mut q = Profile::new("http://h/rest/openehr/v1", Some(String::new()), Auth::None);
        q.server_type = crate::profiles::ServerType::BetterPlatform;
        assert_eq!(
            q.better_composition_url("c1", "restore").as_deref(),
            Some("http://h/rest/v1/composition/c1/restore")
        );
    }

    #[test]
    fn parses_ehr_status_summary() {
        let v = json!({"_type":"EHR_STATUS","uid":{"value":"u1::sys::1"},"archetype_node_id":"openEHR-EHR-EHR_STATUS.generic.v1",
            "subject":{"external_ref":{"id":{"value":"p-42"},"namespace":"demo"}},"is_queryable":true,"is_modifiable":false});
        let s = parse_ehr_status(&v);
        assert_eq!(s.uid.as_deref(), Some("u1::sys::1"));
        assert_eq!(s.subject_id.as_deref(), Some("p-42"));
        assert_eq!(s.subject_namespace.as_deref(), Some("demo"));
        assert_eq!((s.is_queryable, s.is_modifiable), (Some(true), Some(false)));
        assert_eq!(parse_ehr_status(&json!({})), EhrStatusSummary::default());
    }

    #[test]
    fn count_parsing_matches_tauri() {
        assert_eq!(parse_count("42"), Some(42));
        assert_eq!(parse_count("3.0"), Some(3));
        assert_eq!(parse_count("17"), Some(17));
        assert_eq!(parse_count("not a number"), None);
        assert_eq!(parse_count("—"), None);
    }

    #[test]
    fn composition_url_rejects_path_tricks() {
        let p = Profile::new("http://h", None, Auth::None);
        assert!(p
            .composition_url("9c2c5c5e-1c1b", "c1a2::local.ehrbase.org::1")
            .is_ok());
        assert!(p.composition_url("../x", "u").is_err());
        assert!(p.composition_url("e", "u?x=1").is_err());
        assert!(p.composition_url("e", "a/b").is_err());
    }

    #[test]
    fn versions_parse_like_tauri() {
        let body = json!([
            { "version_id": { "value": "c1::sys::2" }, "preceding_version_uid": "c1::sys::1",
              "audits": [{ "change_type": { "value": "modification" }, "committer": { "name": "Dr. A" },
                           "time_committed": { "value": "2026-01-02T03:04:05Z" }, "description": { "value": "fix" } }] },
            { "version_id": { "value": "c1::sys::1" } }
        ]);
        let v = parse_versions(&body);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].version_id, "c1::sys::2");
        assert_eq!(v[0].preceding.as_deref(), Some("c1::sys::1"));
        assert_eq!(v[0].change_type.as_deref(), Some("modification"));
        assert_eq!(v[0].committer.as_deref(), Some("Dr. A"));
        assert_eq!(v[0].description.as_deref(), Some("fix"));
        assert_eq!(v[1].committer, None);
        assert_eq!(
            parse_versions(&json!({ "items": [{ "version_id": { "value": "x" } }] })).len(),
            1
        );
        assert!(parse_versions(&json!({})).is_empty());
        assert_eq!(versioned_object_uid("abc::sys::3"), "abc");
        assert_eq!(versioned_object_uid("abc"), "abc");
    }

    #[test]
    fn create_ehr_body_matches_tauri() {
        let plain = build_create_ehr_body(&CreateEhr {
            is_queryable: true,
            is_modifiable: false,
            ..Default::default()
        });
        assert_eq!(plain["_type"], "EHR_STATUS");
        assert_eq!(plain["is_modifiable"], false);
        assert_eq!(plain["subject"], json!({ "_type": "PARTY_SELF" }));
        let with_subject = build_create_ehr_body(&CreateEhr {
            subject_id: Some("P-1".into()),
            subject_namespace: Some("hosp".into()),
            is_queryable: true,
            is_modifiable: true,
            ehr_id: Some("0e0f".into()),
        });
        // The custom id travels in the URL (`PUT /ehr/{id}`), not in the body.
        assert_eq!(with_subject["_type"], "EHR_STATUS");
        assert!(with_subject.get("ehr_id").is_none());
        assert_eq!(
            with_subject["subject"]["external_ref"]["id"]["scheme"],
            "hosp"
        );
        assert_eq!(with_subject["subject"]["external_ref"]["namespace"], "hosp");
        // A subject needs both id and namespace.
        let half = build_create_ehr_body(&CreateEhr {
            subject_id: Some("P-1".into()),
            is_queryable: true,
            is_modifiable: true,
            ..Default::default()
        });
        assert_eq!(half["subject"], json!({ "_type": "PARTY_SELF" }));
    }

    #[test]
    fn latest_version_is_chosen_by_commit_time_not_position() {
        let row = |t: Option<&str>| VersionRow {
            version_id: String::new(),
            preceding: None,
            change_type: None,
            committer: None,
            time_committed: t.map(String::from),
            description: None,
        };
        assert_eq!(
            latest_version_index(&[
                row(Some("2026-08-21T10:00:00Z")),
                row(Some("2026-08-20T09:00:00Z"))
            ]),
            0
        );
        assert_eq!(
            latest_version_index(&[
                row(Some("2026-08-20T09:00:00Z")),
                row(Some("2026-08-21T10:00:00Z"))
            ]),
            1
        );
        assert_eq!(latest_version_index(&[row(None), row(None)]), 0);
        assert_eq!(latest_version_index(&[]), 0);
    }

    #[test]
    fn ehr_delete_routing_follows_server_type() {
        use crate::profiles::ServerType;
        let mut p = Profile::new(
            "http://h/ehrbase/",
            None,
            Auth::Basic {
                user: "u".into(),
                password: "p".into(),
            },
        );
        p.admin_auth = Some(Auth::Basic {
            user: "admin".into(),
            password: "a".into(),
        });
        p.server_type = ServerType::Ehrbase;
        let (url, auth) = p.delete_ehr_target("e1");
        assert_eq!(url, "http://h/ehrbase/rest/admin/ehr/e1");
        assert!(matches!(auth, Auth::Basic { ref user, .. } if user == "admin"));
        p.server_type = ServerType::FerroEhr;
        assert_eq!(
            p.delete_ehr_target("e1").0,
            "http://h/ehrbase/rest/openehr/v1/admin/ehr/e1"
        );
        p.server_type = ServerType::Generic;
        let (url, auth) = p.delete_ehr_target("e1");
        assert_eq!(url, "http://h/ehrbase/rest/openehr/v1/ehr/e1");
        assert!(matches!(auth, Auth::Basic { ref user, .. } if user == "u"));
        p.server_type = ServerType::Ehrbase;
        p.admin_auth = None;
        assert!(matches!(p.delete_ehr_target("e1").1, Auth::Basic { ref user, .. } if user == "u"));
    }
}
