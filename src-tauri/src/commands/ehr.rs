use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Semaphore;
use uuid::Uuid;

use super::server::{create_client, get_profile_by_id, make_request, AuthMethod, ServerType};
use crate::inspector::{send_instrumented, InstrumentedResponse};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhrSummary {
    pub ehr_id: String,
    pub system_id: Option<String>,
    pub time_created: Option<String>,
    pub subject_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhrDetail {
    pub ehr_id: String,
    pub system_id: Option<String>,
    pub time_created: Option<String>,
    pub is_modifiable: Option<bool>,
    pub is_queryable: Option<bool>,
    pub subject_id: Option<String>,
    pub subject_namespace: Option<String>,
    /// The full EHR_STATUS as the CDR returned it, including `other_details`.
    pub ehr_status: Option<Value>,
    pub compositions: Vec<CompositionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositionSummary {
    pub uid: String,
    pub template_id: Option<String>,
    pub name: Option<String>,
    pub composer: Option<String>,
    pub time_committed: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhrListResponse {
    pub ehrs: Vec<EhrSummary>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    /// False when the requested sort couldn't actually be applied — the CDR
    /// rejected `ORDER BY` on the sort field and `list_ehrs` fell back to an
    /// unsorted query (see `is_order_by_unsupported`). The frontend uses
    /// this to tell the user sorting isn't supported rather than implying
    /// the shown order matches what they asked for.
    pub sort_applied: bool,
    /// True if there is at least one more EHR beyond this page. `list_ehrs`
    /// determines this by requesting `limit + 1` rows and checking whether
    /// the extra row came back (see `list_ehrs`), which is exact — unlike
    /// `total` below, it doesn't depend on a separate, potentially
    /// unsupported COUNT query. The frontend uses this to disable "Next"
    /// once the last page is reached instead of always allowing it.
    pub has_more: bool,
}

/// Whitelisted EHR-list sort fields, mapped to their AQL path expressions.
/// A whitelist (rather than interpolating the caller-supplied field name
/// straight into the query) is what makes it safe to build the `ORDER BY`
/// clause via string formatting in `build_ehr_list_aql` below.
fn sort_field_path(field: &str) -> Option<&'static str> {
    match field {
        "time_created" => Some("e/time_created/value"),
        "ehr_id" => Some("e/ehr_id/value"),
        "system_id" => Some("e/system_id/value"),
        _ => None,
    }
}

/// Builds the AQL query used by `list_ehrs`, including an `ORDER BY` clause
/// for the given sort field/direction. Both default to `time_created DESC`
/// (newest first) when omitted, matching the app's historical default
/// ordering (see PRD-0001).
///
/// Always appends `e/ehr_id/value ASC` as a secondary sort key (unless
/// `ehr_id` is itself the primary field) so ties on the primary field — e.g.
/// several EHRs created in the same instant — get a total, stable order.
/// Without one, a CDR is free to return tied rows in a different relative
/// order across separate paginated queries, which could duplicate or skip
/// rows across page boundaries.
fn build_ehr_list_aql(
    offset: usize,
    limit: usize,
    sort_by: Option<&str>,
    sort_dir: Option<&str>,
) -> Result<String, String> {
    let field = sort_by.unwrap_or("time_created");
    let path =
        sort_field_path(field).ok_or_else(|| format!("Unsupported sort field: {}", field))?;

    let dir = match sort_dir.unwrap_or("desc").to_ascii_lowercase().as_str() {
        "asc" => "ASC",
        "desc" => "DESC",
        other => return Err(format!("Unsupported sort direction: {}", other)),
    };

    let tiebreaker = if field == "ehr_id" {
        String::new()
    } else {
        ", e/ehr_id/value ASC".to_string()
    };

    Ok(format!(
        "SELECT e/ehr_id/value, e/time_created/value, e/system_id/value FROM EHR e \
         ORDER BY {} {}{} LIMIT {} OFFSET {}",
        path, dir, tiebreaker, limit, offset
    ))
}

/// Same `SELECT`/`FROM`/`LIMIT`/`OFFSET` as `build_ehr_list_aql`, but with no
/// `ORDER BY` at all — the fallback used when the CDR rejects sorting on
/// EHR-level attributes (see `list_ehrs`).
fn build_ehr_list_aql_unsorted(offset: usize, limit: usize) -> String {
    format!(
        "SELECT e/ehr_id/value, e/time_created/value, e/system_id/value FROM EHR e LIMIT {} OFFSET {}",
        limit, offset
    )
}

/// Detects the specific "`ORDER BY` on an EHR-level attribute isn't
/// implemented" error some CDRs return for this query shape — confirmed
/// against a real EHRBase instance, which rejects `ORDER BY e/time_created/value`
/// the same way it's documented (in `build_ehr_search_aql` above) to reject
/// `WHERE` on EHR-level paths, even though the AQL spec allows both. Kept
/// narrow (requires `order_by` plus a not-implemented/not-supported phrase)
/// so it doesn't swallow unrelated 400s from `list_ehrs`'s query — those
/// still surface as a normal error.
fn is_order_by_unsupported(response_body: &str) -> bool {
    let lower = response_body.to_ascii_lowercase();
    lower.contains("order_by")
        && (lower.contains("not implemented") || lower.contains("not supported"))
}

/// Splits off the lookahead row from a page fetched with `limit + 1`
/// requested (see `list_ehrs`'s `fetch_limit`): returns the page truncated
/// back down to `limit` rows, plus whether an extra row beyond it was
/// actually present — i.e. whether another page exists. This is exact,
/// unlike `EhrListResponse.total`, which doesn't require a separate COUNT
/// query the CDR may not support.
fn split_lookahead_page<T>(mut rows: Vec<T>, limit: usize) -> (Vec<T>, bool) {
    let has_more = rows.len() > limit;
    rows.truncate(limit);
    (rows, has_more)
}

#[tauri::command]
pub async fn list_ehrs(
    app: tauri::AppHandle,
    server_id: String,
    offset: usize,
    limit: usize,
    sort_by: Option<String>,
    sort_dir: Option<String>,
) -> Result<EhrListResponse, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();
    let url = format!("{}/query/aql", base);

    // Request one extra row beyond `limit` so we can tell whether another
    // page exists (see `has_more` below) without a separate COUNT query.
    let fetch_limit = limit.saturating_add(1);

    // Use AQL to list EHRs since the REST API list endpoint varies by implementation
    let aql = build_ehr_list_aql(offset, fetch_limit, sort_by.as_deref(), sort_dir.as_deref())?;
    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::POST, &url, &profile.auth_method)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({ "q": aql })),
    )
    .await?;

    // Some CDRs (confirmed: EHRBase) don't implement `ORDER BY` on EHR-level
    // attributes. Rather than surfacing a hard error and leaving the EHR
    // Browser unusable on those servers, retry once without the ORDER BY
    // clause; `sort_applied: false` in the response tells the frontend the
    // requested order wasn't actually honored, so it can say so instead of
    // silently showing unsorted results as if they were sorted.
    let (resp, sort_applied) = if !resp.is_success && is_order_by_unsupported(&resp.body) {
        let fallback_aql = build_ehr_list_aql_unsorted(offset, fetch_limit);
        let fallback_resp = send_instrumented(
            &app,
            &client,
            make_request(&client, reqwest::Method::POST, &url, &profile.auth_method)
                .header("Content-Type", "application/json")
                .json(&serde_json::json!({ "q": fallback_aql })),
        )
        .await?;
        (fallback_resp, false)
    } else {
        (resp, true)
    };

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    let body: Value =
        serde_json::from_str(&resp.body).map_err(|e| format!("Failed to parse response: {}", e))?;

    let rows = body
        .get("rows")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();

    let ehrs: Vec<EhrSummary> = rows
        .iter()
        .filter_map(|row| {
            let arr = row.as_array()?;
            Some(EhrSummary {
                ehr_id: arr.first()?.as_str()?.to_string(),
                time_created: arr.get(1).and_then(|v| v.as_str()).map(String::from),
                system_id: arr.get(2).and_then(|v| v.as_str()).map(String::from),
                subject_id: None,
            })
        })
        .collect();

    let (ehrs, has_more) = split_lookahead_page(ehrs, limit);

    let total = ehrs.len() + offset; // Approximate — exact total requires separate count query

    Ok(EhrListResponse {
        total,
        offset,
        limit,
        ehrs,
        sort_applied,
        has_more,
    })
}

/// The EHR_STATUS embedded in an EHR resource, if the CDR inlined it. The
/// openEHR REST API only promises an OBJECT_REF there (EHRBase sends one), in
/// which case the status has to be fetched from `/ehr/{ehr_id}/ehr_status`.
fn inline_ehr_status(ehr: &Value) -> Option<&Value> {
    ehr.get("ehr_status")
        .filter(|status| status.get("is_modifiable").is_some())
}

#[tauri::command]
pub async fn get_ehr_detail(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
) -> Result<EhrDetail, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    // Fetch EHR status
    let status_url = format!("{}/ehr/{}", base, ehr_id);
    let ehr_resp = send_instrumented(
        &app,
        &client,
        make_request(
            &client,
            reqwest::Method::GET,
            &status_url,
            &profile.auth_method,
        )
        .header("Accept", "application/json"),
    )
    .await?;

    let ehr_json: Value = if ehr_resp.is_success {
        serde_json::from_str(&ehr_resp.body).map_err(|e| format!("Failed to parse EHR: {}", e))?
    } else {
        Value::Null
    };

    let system_id = ehr_json
        .get("system_id")
        .and_then(|s| s.get("value"))
        .and_then(|v| v.as_str())
        .map(String::from);

    let time_created = ehr_json
        .get("time_created")
        .and_then(|s| s.get("value"))
        .and_then(|v| v.as_str())
        .map(String::from);

    let ehr_status = match inline_ehr_status(&ehr_json) {
        Some(status) => Some(status.clone()),
        None if ehr_resp.is_success => {
            let url = build_ehr_status_url(base, &ehr_id, None, None);
            // A failed status fetch leaves the flags unknown rather than
            // hiding the rest of the EHR.
            fetch_ehr_status(&app, &client, &url, &profile.auth_method)
                .await
                .unwrap_or_default()
        }
        None => None,
    };

    let status_bool = |key: &str| ehr_status.as_ref()?.get(key)?.as_bool();
    let is_modifiable = status_bool("is_modifiable");
    let is_queryable = status_bool("is_queryable");

    // Extract subject identity from EHR status
    let subject_str = |pointer: &str| {
        ehr_status
            .as_ref()?
            .pointer(pointer)?
            .as_str()
            .map(String::from)
    };
    let subject_id = subject_str("/subject/external_ref/id/value");
    let subject_namespace = resolve_subject_namespace(
        subject_str("/subject/external_ref/namespace"),
        subject_str("/subject/external_ref/id/scheme"),
    );

    // Fetch compositions via AQL
    let aql = format!(
        "SELECT c/uid/value, c/archetype_details/template_id/value, c/name/value, c/composer/name, c/context/start_time/value \
         FROM EHR e CONTAINS COMPOSITION c WHERE e/ehr_id/value = '{}' ORDER BY c/context/start_time/value DESC",
        ehr_id
    );

    let query_url = format!("{}/query/aql", base);
    let comp_resp = send_instrumented(
        &app,
        &client,
        make_request(
            &client,
            reqwest::Method::POST,
            &query_url,
            &profile.auth_method,
        )
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({ "q": aql })),
    )
    .await?;

    let compositions = if comp_resp.is_success {
        let body: Value = serde_json::from_str(&comp_resp.body)
            .map_err(|e| format!("Failed to parse compositions: {}", e))?;

        body.get("rows")
            .and_then(|r| r.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        let arr = row.as_array()?;
                        Some(CompositionSummary {
                            uid: arr.first()?.as_str()?.to_string(),
                            template_id: arr.get(1).and_then(|v| v.as_str()).map(String::from),
                            name: arr.get(2).and_then(|v| v.as_str()).map(String::from),
                            composer: arr.get(3).and_then(|v| v.as_str()).map(String::from),
                            time_committed: arr.get(4).and_then(|v| v.as_str()).map(String::from),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    Ok(EhrDetail {
        ehr_id,
        system_id,
        time_created,
        is_modifiable,
        is_queryable,
        subject_id,
        subject_namespace,
        ehr_status,
        compositions,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEhrRequest {
    pub subject_namespace: Option<String>,
    pub subject_id: Option<String>,
    pub is_queryable: Option<bool>,
    pub is_modifiable: Option<bool>,
    pub ehr_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEhrResponse {
    pub ehr_id: String,
    pub system_id: Option<String>,
    pub time_created: Option<String>,
}

/// Stands in for `external_ref.namespace` when the user's namespace can't go
/// there; `external_ref.id.scheme` then holds the real one. Releases up to
/// 0.16.0 wrote every subject this way.
const PLACEHOLDER_SUBJECT_NAMESPACE: &str = "external";

/// Whether EHRBase accepts `namespace` as `external_ref.namespace`. It is
/// stricter than the openEHR specification: dots and `=` are refused too.
fn is_valid_ref_namespace(namespace: &str) -> bool {
    namespace.starts_with(|c: char| c.is_ascii_alphabetic())
        && namespace
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_:/&+?".contains(c))
}

/// The subject namespace of an EHR: `external_ref.namespace`, except for
/// subjects carrying the placeholder, where it is the id's scheme.
fn resolve_subject_namespace(namespace: Option<String>, scheme: Option<String>) -> Option<String> {
    match namespace.as_deref() {
        Some(PLACEHOLDER_SUBJECT_NAMESPACE) => scheme.or(namespace),
        _ => namespace,
    }
}

/// The EHR_STATUS `subject` for an external identity. CDRs look subjects up
/// by `external_ref.namespace`, so the namespace goes there when it is valid.
fn build_subject_json(subject_id: &str, subject_namespace: &str) -> Value {
    let ref_namespace = if is_valid_ref_namespace(subject_namespace) {
        subject_namespace
    } else {
        PLACEHOLDER_SUBJECT_NAMESPACE
    };

    serde_json::json!({
        "_type": "PARTY_SELF",
        "external_ref": {
            "_type": "PARTY_REF",
            "id": {
                "_type": "GENERIC_ID",
                "value": subject_id,
                "scheme": subject_namespace
            },
            "namespace": ref_namespace,
            "type": "PERSON"
        }
    })
}

/// Builds the EHR_STATUS JSON object for an EHR creation request.
///
/// `archetype_details` is technically mandatory on any LOCATABLE that is an
/// archetype root (per the RM's Archetyped_valid invariant): EHR_STATUS sets
/// `archetype_node_id`, so it's a root and needs `archetype_details` with a
/// matching `archetype_id`. EHRBase fills this in server-side if it's
/// missing, but stricter CDRs (e.g. FerroEHR) reject the request with a 422
/// if it's absent, so we always supply it here.
fn build_ehr_status_json(request: &CreateEhrRequest) -> serde_json::Value {
    let mut ehr_status = serde_json::json!({
        "_type": "EHR_STATUS",
        "archetype_node_id": "openEHR-EHR-EHR_STATUS.generic.v1",
        "archetype_details": {
            "_type": "ARCHETYPED",
            "archetype_id": {
                "_type": "ARCHETYPE_ID",
                "value": "openEHR-EHR-EHR_STATUS.generic.v1"
            },
            "rm_version": "1.0.4"
        },
        "name": {
            "_type": "DV_TEXT",
            "value": "EHR Status"
        },
        "subject": {
            "_type": "PARTY_SELF"
        },
        "is_queryable": request.is_queryable.unwrap_or(true),
        "is_modifiable": request.is_modifiable.unwrap_or(true)
    });

    // Override subject if external identity is provided
    if let (Some(subject_id), Some(subject_namespace)) =
        (&request.subject_id, &request.subject_namespace)
    {
        ehr_status["subject"] = build_subject_json(subject_id, subject_namespace);
    }

    ehr_status
}

#[tauri::command]
pub async fn create_ehr(
    app: tauri::AppHandle,
    server_id: String,
    request: CreateEhrRequest,
) -> Result<CreateEhrResponse, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let ehr_status = build_ehr_status_json(&request);

    // For EHR creation, EHRBase expects the EHR_STATUS object directly, not wrapped
    let request_body = if let Some(ehr_id) = &request.ehr_id {
        // If custom EHR ID is provided, we need to wrap it alongside ehr_status
        serde_json::json!({
            "ehr_id": {
                "_type": "HIER_OBJECT_ID",
                "value": ehr_id
            },
            "ehr_status": ehr_status
        })
    } else {
        // Otherwise, send EHR_STATUS directly as the root object
        ehr_status
    };

    let url = format!("{}/ehr", base);
    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::POST, &url, &profile.auth_method)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&request_body),
    )
    .await?;

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    // EHRBase returns 201 Created with Location header, but empty body
    // Extract EHR ID from Location header: /rest/openehr/v1/ehr/{ehr_id}
    let location = resp
        .headers
        .get("location")
        .ok_or("Location header not found in response")?;

    // Extract EHR ID from the location path
    let ehr_id = location
        .split('/')
        .next_back()
        .ok_or("Could not extract EHR ID from Location header")?
        .to_string();

    Ok(CreateEhrResponse {
        ehr_id,
        system_id: None,
        time_created: None,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateEhrStatusRequest {
    pub is_queryable: bool,
    pub is_modifiable: bool,
    pub subject_namespace: Option<String>,
    pub subject_id: Option<String>,
}

#[tauri::command]
pub async fn update_ehr_status(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    request: UpdateEhrStatusRequest,
) -> Result<String, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    // First, fetch current EHR status to get the version UID
    let get_url = format!("{}/ehr/{}/ehr_status", base, ehr_id);
    let get_resp = send_instrumented(
        &app,
        &client,
        make_request(
            &client,
            reqwest::Method::GET,
            &get_url,
            &profile.auth_method,
        )
        .header("Accept", "application/json"),
    )
    .await?;

    if !get_resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            get_resp.status, get_resp.body
        ));
    }

    let current_status: Value = serde_json::from_str(&get_resp.body)
        .map_err(|e| format!("Failed to parse current status: {}", e))?;

    let version_uid = current_status
        .get("uid")
        .and_then(|u| u.get("value"))
        .and_then(|v| v.as_str())
        .ok_or("Version UID not found in current status")?;

    // Build updated EHR status
    let mut updated_status = current_status.clone();
    updated_status["is_queryable"] = serde_json::json!(request.is_queryable);
    updated_status["is_modifiable"] = serde_json::json!(request.is_modifiable);

    // Update subject if provided
    if let (Some(subject_id), Some(subject_namespace)) =
        (request.subject_id, request.subject_namespace)
    {
        updated_status["subject"] = build_subject_json(&subject_id, &subject_namespace);
    }

    // PUT request with If-Match header
    let put_url = format!("{}/ehr/{}/ehr_status", base, ehr_id);
    let put_resp = send_instrumented(
        &app,
        &client,
        make_request(
            &client,
            reqwest::Method::PUT,
            &put_url,
            &profile.auth_method,
        )
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header("If-Match", version_uid)
        .json(&updated_status),
    )
    .await?;

    if !put_resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            put_resp.status, put_resp.body
        ));
    }

    Ok("EHR status updated successfully".to_string())
}

#[tauri::command]
pub async fn delete_ehr(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
) -> Result<String, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    // The standard openEHR REST API does not support DELETE on EHR.
    // EHRBase provides an admin API for EHR deletion.
    let (url, auth) = match profile.server_type {
        ServerType::Ehrbase => {
            let admin_auth = profile
                .admin_auth_method
                .as_ref()
                .unwrap_or(&profile.auth_method);
            (
                // EHRbase mounts its admin API beside, not under, the openEHR REST root.
                format!(
                    "{}/rest/admin/ehr/{}",
                    profile.base_url.trim_end_matches('/'),
                    ehr_id
                ),
                admin_auth.clone(),
            )
        }
        // FerroEHR's admin API is nested under the openEHR REST API base
        // path, unlike EHRbase's sibling `/rest/admin/...` mount.
        ServerType::FerroEhr => {
            let admin_auth = profile
                .admin_auth_method
                .as_ref()
                .unwrap_or(&profile.auth_method);
            (format!("{}/admin/ehr/{}", base, ehr_id), admin_auth.clone())
        }
        _ => (
            format!("{}/ehr/{}", base, ehr_id),
            profile.auth_method.clone(),
        ),
    };
    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::DELETE, &url, &auth),
    )
    .await?;

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    Ok(format!("EHR {} deleted successfully", ehr_id))
}

// --- DIRECTORY (OEH-27) ---

/// Builds the URL for the openEHR `DIRECTORY` resource.
///
/// - `version_uid: None` → the latest version: `GET /ehr/{ehr_id}/directory`
///   (optionally combined with a `version_at_time` query param).
/// - `version_uid: Some(uid)` → a specific historical version:
///   `GET /ehr/{ehr_id}/directory/{version_uid}`.
fn build_directory_url(
    base: &str,
    ehr_id: &str,
    version_uid: Option<&str>,
    version_at_time: Option<&str>,
) -> String {
    let path = match version_uid {
        Some(uid) => format!("{}/ehr/{}/directory/{}", base, ehr_id, uid),
        None => format!("{}/ehr/{}/directory", base, ehr_id),
    };

    match version_at_time {
        Some(time) => match reqwest::Url::parse(&path) {
            Ok(mut url) => {
                url.query_pairs_mut().append_pair("version_at_time", time);
                url.to_string()
            }
            // Malformed base URL — fall back to the un-parameterized path;
            // the request will fail downstream with a clearer connection error.
            Err(_) => path,
        },
        None => path,
    }
}

/// Formats a non-2xx response as the `Err(String)` surfaced to the frontend.
fn http_error(resp: &InstrumentedResponse) -> String {
    format!("Server returned HTTP {}: {}", resp.status, resp.body)
}

/// Shared GET + response handling for both DIRECTORY commands below (they
/// differ only in how `url` is built) — sends the request, treats a 404 as
/// "no directory" (`Ok(None)`, since that's an expected, common state rather
/// than a failure), and parses the body into JSON on any other success.
///
/// The DIRECTORY's FOLDER/OBJECT_REF nesting is arbitrary-depth and
/// data-driven, so — like `composition::get_composition` — the response is
/// passed through as raw JSON rather than modeled with a Rust struct.
async fn fetch_directory(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    url: &str,
    auth: &AuthMethod,
) -> Result<Option<Value>, String> {
    let resp = send_instrumented(
        app,
        client,
        make_request(client, reqwest::Method::GET, url, auth).header("Accept", "application/json"),
    )
    .await?;

    if resp.status == 404 {
        return Ok(None);
    }

    if !resp.is_success {
        return Err(http_error(&resp));
    }

    serde_json::from_str(&resp.body)
        .map(Some)
        .map_err(|e| format!("Failed to parse directory: {}", e))
}

/// Fetches the latest (or, if `version_at_time` is given, the version in
/// effect at that instant) DIRECTORY folder hierarchy for an EHR.
#[tauri::command]
pub async fn get_directory(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    version_at_time: Option<String>,
) -> Result<Option<Value>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = build_directory_url(base, &ehr_id, None, version_at_time.as_deref());
    fetch_directory(&app, &client, &url, &profile.auth_method).await
}

/// Fetches a specific historical version of the DIRECTORY, identified by its
/// version UID (as returned in the `ETag`/`Location` of a prior DIRECTORY
/// write, or from `get_directory`'s response `uid`).
#[tauri::command]
pub async fn get_directory_version(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    version_uid: String,
) -> Result<Option<Value>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = build_directory_url(base, &ehr_id, Some(&version_uid), None);
    fetch_directory(&app, &client, &url, &profile.auth_method).await
}

/// Creates the DIRECTORY for an EHR that doesn't have one yet.
///
/// POSTs `folder` (a full FOLDER structure: `_type`, `name`, and optional
/// `items`/`folders`) to the DIRECTORY resource, then re-fetches it via GET
/// rather than trusting the POST response body — servers vary in whether
/// that body is present at all (some return 201 with an empty body and only
/// a `Location`/`ETag`), so re-fetching is the one path that always yields
/// the server's canonical stored representation (assigned `uid`, any
/// server-side normalization).
#[tauri::command]
pub async fn create_directory(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    folder: Value,
) -> Result<Value, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();
    let url = build_directory_url(base, &ehr_id, None, None);

    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::POST, &url, &profile.auth_method)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&folder),
    )
    .await?;

    if !resp.is_success {
        return Err(http_error(&resp));
    }

    fetch_directory(&app, &client, &url, &profile.auth_method)
        .await?
        .ok_or_else(|| "Directory was created but could not be re-fetched".to_string())
}

/// Replaces the DIRECTORY's FOLDER hierarchy in place.
///
/// `preceding_version_uid` must be the `uid.value` of the directory version
/// currently on screen (from a prior `get_directory`/`create_directory`
/// call) — sent as `If-Match` so the server rejects the write with a 409/412
/// if the DIRECTORY changed underneath the client since it was loaded,
/// rather than silently clobbering that change. See `update_ehr_status` for
/// the same optimistic-concurrency pattern.
#[tauri::command]
pub async fn update_directory(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    folder: Value,
    preceding_version_uid: String,
) -> Result<Value, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();
    let url = build_directory_url(base, &ehr_id, None, None);

    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::PUT, &url, &profile.auth_method)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("If-Match", preceding_version_uid)
            .json(&folder),
    )
    .await?;

    if !resp.is_success {
        return Err(http_error(&resp));
    }

    fetch_directory(&app, &client, &url, &profile.auth_method)
        .await?
        .ok_or_else(|| "Directory was updated but could not be re-fetched".to_string())
}

/// Builds the URL for deleting the DIRECTORY: the base DIRECTORY resource
/// URL plus a `version_uid` query parameter identifying the version being
/// deleted (the openEHR REST API's optimistic-concurrency guard for this
/// endpoint — unlike composition/EHR deletion, DIRECTORY has no per-version
/// path segment to address instead).
fn build_directory_delete_url(base: &str, ehr_id: &str, preceding_version_uid: &str) -> String {
    let directory_url = build_directory_url(base, ehr_id, None, None);

    match reqwest::Url::parse(&directory_url) {
        Ok(mut u) => {
            u.query_pairs_mut()
                .append_pair("version_uid", preceding_version_uid);
            u.to_string()
        }
        // Malformed base URL — fall back to manual interpolation; the
        // request will fail downstream with a clearer connection error.
        Err(_) => format!(
            "{}?version_uid={}",
            directory_url,
            urlencoding::encode(preceding_version_uid)
        ),
    }
}

/// Deletes the DIRECTORY entirely.
///
/// `preceding_version_uid` is the same optimistic-concurrency guard as
/// `update_directory`, but unlike composition/EHR deletion (which address
/// the resource by path segment) the openEHR REST API takes it as a
/// `version_uid` query parameter on DELETE — the DIRECTORY resource itself
/// has no per-version path.
#[tauri::command]
pub async fn delete_directory(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    preceding_version_uid: String,
) -> Result<String, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();
    let url = build_directory_delete_url(base, &ehr_id, &preceding_version_uid);

    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::DELETE, &url, &profile.auth_method),
    )
    .await?;

    if !resp.is_success {
        return Err(http_error(&resp));
    }

    Ok(format!("Directory for EHR {} deleted successfully", ehr_id))
}

// --- EHR_STATUS version fetch / at-time (OEH-47) ---
//
// EHR_STATUS is a VERSIONED_OBJECT, same as compositions and DIRECTORY, so
// its "current or historical version" resource shape mirrors the DIRECTORY
// functions above one-for-one:
// - `version_uid: None` → the latest version: `GET /ehr/{ehr_id}/ehr_status`
//   (optionally combined with a `version_at_time` query param).
// - `version_uid: Some(uid)` → a specific historical version:
//   `GET /ehr/{ehr_id}/ehr_status/{version_uid}`.

fn build_ehr_status_url(
    base: &str,
    ehr_id: &str,
    version_uid: Option<&str>,
    version_at_time: Option<&str>,
) -> String {
    let path = match version_uid {
        Some(uid) => format!("{}/ehr/{}/ehr_status/{}", base, ehr_id, uid),
        None => format!("{}/ehr/{}/ehr_status", base, ehr_id),
    };

    match version_at_time {
        Some(time) => match reqwest::Url::parse(&path) {
            Ok(mut url) => {
                url.query_pairs_mut().append_pair("version_at_time", time);
                url.to_string()
            }
            // Malformed base URL — fall back to the un-parameterized path;
            // the request will fail downstream with a clearer connection error.
            Err(_) => path,
        },
        None => path,
    }
}

/// Shared GET + response handling for the EHR_STATUS commands below — like
/// `fetch_directory`, a 404 is treated as "no such version" (`Ok(None)`)
/// rather than a hard failure, since every EHR has *a* current EHR_STATUS but
/// a `version_at_time` before creation or a stale `version_uid` legitimately
/// has none.
async fn fetch_ehr_status(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    url: &str,
    auth: &AuthMethod,
) -> Result<Option<Value>, String> {
    let resp = send_instrumented(
        app,
        client,
        make_request(client, reqwest::Method::GET, url, auth).header("Accept", "application/json"),
    )
    .await?;

    if resp.status == 404 {
        return Ok(None);
    }

    if !resp.is_success {
        return Err(http_error(&resp));
    }

    serde_json::from_str(&resp.body)
        .map(Some)
        .map_err(|e| format!("Failed to parse EHR_STATUS: {}", e))
}

/// Fetches the latest (or, if `version_at_time` is given, the version in
/// effect at that instant) EHR_STATUS for an EHR — the "at a point in time"
/// view for the Status history tab.
#[tauri::command]
pub async fn get_ehr_status(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    version_at_time: Option<String>,
) -> Result<Option<Value>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = build_ehr_status_url(base, &ehr_id, None, version_at_time.as_deref());
    fetch_ehr_status(&app, &client, &url, &profile.auth_method).await
}

/// Fetches a specific historical version of the EHR_STATUS, identified by its
/// version UID (as returned by `get_ehr_status_versions`' `version_id`).
#[tauri::command]
pub async fn get_ehr_status_version(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    version_uid: String,
) -> Result<Option<Value>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = build_ehr_status_url(base, &ehr_id, Some(&version_uid), None);
    fetch_ehr_status(&app, &client, &url, &profile.auth_method).await
}

// --- VERSIONED_EHR_STATUS / VERSIONED_DIRECTORY revision history (OEH-47) ---
//
// Both EHR_STATUS and DIRECTORY are VERSIONED_OBJECTs with the same
// `revision_history` resource compositions already use (see
// `composition::get_composition_versions`), so together with that command
// this trio lets the Contributions tab reconstruct a full commit list for an
// EHR by unioning all three — openEHR has no single "list contributions for
// an EHR" endpoint, but every contribution shows up as an entry in exactly
// one of these three revision histories.

/// The AUDIT_DETAILS attached to one entry in a VERSIONED_OBJECT's revision
/// history. Structurally identical to `composition::CommitAudit`; kept as its
/// own type here (rather than importing that one) so the EHR-level revision
/// history commands don't reach into the composition module for an
/// unrelated concept — same reasoning as `contribution::ContributionAudit`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevisionCommitAudit {
    pub change_type: Option<String>,
    pub committer_name: Option<String>,
    pub time_committed: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevisionHistoryEntry {
    pub version_id: String,
    pub preceding_version_uid: Option<String>,
    pub commit_audit: Option<RevisionCommitAudit>,
    pub time_committed: Option<String>,
}

/// Parses a `GET .../versioned_{ehr_status,directory}/revision_history`
/// response body into a flat list of entries. Mirrors the inline parsing in
/// `composition::get_composition_versions` — pulled out into its own
/// function here so the EHR_STATUS and DIRECTORY revision-history commands
/// below share one implementation instead of duplicating it a second time.
fn parse_revision_history(body: &Value) -> Vec<RevisionHistoryEntry> {
    let items = body
        .as_array()
        .or_else(|| body.get("items").and_then(|i| i.as_array()))
        .cloned()
        .unwrap_or_default();

    items
        .iter()
        .map(|item| {
            let version_id = item
                .get("version_id")
                .and_then(|v| v.get("value"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let audits = item.get("audits").and_then(|a| a.as_array());
            let first_audit = audits.and_then(|a| a.first());

            let commit_audit = first_audit.map(|audit| RevisionCommitAudit {
                change_type: audit
                    .get("change_type")
                    .and_then(|c| c.get("value"))
                    .and_then(|v| v.as_str())
                    .map(String::from),
                committer_name: audit
                    .get("committer")
                    .and_then(|c| c.get("name"))
                    .and_then(|v| v.as_str())
                    .map(String::from),
                time_committed: audit
                    .get("time_committed")
                    .and_then(|t| t.get("value"))
                    .and_then(|v| v.as_str())
                    .map(String::from),
                description: audit
                    .get("description")
                    .and_then(|d| d.get("value"))
                    .and_then(|v| v.as_str())
                    .map(String::from),
            });

            let time_committed = commit_audit.as_ref().and_then(|a| a.time_committed.clone());

            RevisionHistoryEntry {
                version_id,
                preceding_version_uid: item
                    .get("preceding_version_uid")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                commit_audit,
                time_committed,
            }
        })
        .collect()
}

async fn fetch_revision_history(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    url: &str,
    auth: &AuthMethod,
) -> Result<Vec<RevisionHistoryEntry>, String> {
    let resp = send_instrumented(
        app,
        client,
        make_request(client, reqwest::Method::GET, url, auth).header("Accept", "application/json"),
    )
    .await?;

    // A 404 here means "no such VERSIONED_OBJECT" — most commonly a
    // DIRECTORY that was never created for this EHR (see fetch_directory's
    // own 404 handling above) — which is an empty history, not a failure.
    // Without this, one EHR with no DIRECTORY would fail the whole
    // Contributions-tab reconstruction in EhrBrowser.vue, which unions this
    // with the composition and EHR_STATUS histories via Promise.all.
    if resp.status == 404 {
        return Ok(Vec::new());
    }

    if !resp.is_success {
        return Err(http_error(&resp));
    }

    let body: Value = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Failed to parse revision history: {}", e))?;

    Ok(parse_revision_history(&body))
}

/// EHR_STATUS revision history — the counterpart to
/// `composition::get_composition_versions` for the EHR_STATUS
/// VERSIONED_OBJECT. Backs the Status history tab.
#[tauri::command]
pub async fn get_ehr_status_versions(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
) -> Result<Vec<RevisionHistoryEntry>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = format!(
        "{}/ehr/{}/versioned_ehr_status/revision_history",
        base, ehr_id
    );
    fetch_revision_history(&app, &client, &url, &profile.auth_method).await
}

/// DIRECTORY revision history — completes the trio (alongside composition
/// and EHR_STATUS) that the reconstructed Contributions tab unions together.
#[tauri::command]
pub async fn get_directory_versions(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
) -> Result<Vec<RevisionHistoryEntry>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = format!(
        "{}/ehr/{}/versioned_directory/revision_history",
        base, ehr_id
    );
    fetch_revision_history(&app, &client, &url, &profile.auth_method).await
}

/// Fetches a single VERSION (not just the object's current content) and
/// extracts the CONTRIBUTION it was committed as part of, if the server
/// includes that linkage — the EHR-level counterpart of
/// `composition::get_composition_version_contribution`, shared by the
/// EHR_STATUS and DIRECTORY commands below since both resources expose the
/// same `.../versioned_{type}/version/{version_uid}` shape.
async fn fetch_version_contribution(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    url: &str,
    auth: &AuthMethod,
) -> Result<Option<String>, String> {
    let resp = send_instrumented(
        app,
        client,
        make_request(client, reqwest::Method::GET, url, auth).header("Accept", "application/json"),
    )
    .await?;

    if !resp.is_success {
        return Err(http_error(&resp));
    }

    let body: Value =
        serde_json::from_str(&resp.body).map_err(|e| format!("Failed to parse version: {}", e))?;

    Ok(body
        .get("contribution")
        .and_then(|c| c.get("id"))
        .and_then(|i| i.get("value"))
        .and_then(|v| v.as_str())
        .map(String::from))
}

/// Resolves the CONTRIBUTION a given EHR_STATUS version was committed as
/// part of, for the Status history tab's "View Contribution" action.
///
/// Standard openEHR REST API endpoint:
/// `GET /ehr/{ehr_id}/versioned_ehr_status/version/{version_uid}`.
#[tauri::command]
pub async fn get_ehr_status_version_contribution(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    version_uid: String,
) -> Result<Option<String>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = format!(
        "{}/ehr/{}/versioned_ehr_status/version/{}",
        base, ehr_id, version_uid
    );
    fetch_version_contribution(&app, &client, &url, &profile.auth_method).await
}

/// Resolves the CONTRIBUTION a given DIRECTORY version was committed as part
/// of, for the reconstructed Contributions tab's "View Contribution" action.
///
/// Standard openEHR REST API endpoint:
/// `GET /ehr/{ehr_id}/versioned_directory/version/{version_uid}`.
#[tauri::command]
pub async fn get_directory_version_contribution(
    app: tauri::AppHandle,
    server_id: String,
    ehr_id: String,
    version_uid: String,
) -> Result<Option<String>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = format!(
        "{}/ehr/{}/versioned_directory/version/{}",
        base, ehr_id, version_uid
    );
    fetch_version_contribution(&app, &client, &url, &profile.auth_method).await
}

// --- AQL-backed EHR search (PRD-0013) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhrSearchCriteria {
    /// EHR ID prefix ("starts with") match. Unlike `subject_id` below, this
    /// can't be expressed as a working `LIKE` predicate: confirmed against a
    /// real EHRBase instance, `WHERE e/ehr_id/value LIKE '<prefix>%'`
    /// consistently returns zero rows even when a matching EHR exists.
    /// `ehr_id` is an EHR-level attribute — the same class of path EHRBase
    /// already rejects outright for `time_created` in WHERE clauses (see
    /// `build_ehr_search_aql`) and for `ORDER BY` (see `list_ehrs`) — except
    /// here it fails silently instead of returning an error.
    ///
    /// When the whole value is a full, valid EHR ID (a UUID), equality
    /// *does* work reliably (see `get_ehr_detail`'s composition lookup,
    /// which already relies on `e/ehr_id/value = '<id>'`), so
    /// `build_ehr_search_aql` uses that instead — a complete ID always
    /// finds its EHR in one query, regardless of how many EHRs exist on the
    /// server. A genuine partial prefix has no working predicate at all, so
    /// it's applied as a scanning post-filter in `search_ehrs` instead,
    /// bounded by a scan cap rather than the CDR's own `LIMIT` — see
    /// `search_ehrs` for that loop, and `has_directory` below for the
    /// simpler version of the same post-filter pattern.
    pub ehr_id_prefix: Option<String>,
    pub subject_id: Option<String>,
    pub subject_namespace: Option<String>,
    pub system_id: Option<String>,
    pub modifiable: Option<bool>,
    pub has_compositions: Option<bool>,
    pub created_on: Option<String>,     // YYYY-MM-DD
    pub created_before: Option<String>, // YYYY-MM-DD
    pub created_after: Option<String>,  // YYYY-MM-DD
    /// Whether the EHR has a DIRECTORY (FOLDER structure) set. Unlike the
    /// other criteria, this can't be expressed as an AQL predicate — the
    /// DIRECTORY is only reachable via its own REST resource — so it's
    /// applied as a post-filter in `search_ehrs` after the AQL results come
    /// back (see `filter_by_directory_presence`). Both `true` and `false`
    /// are supported, since the post-filter just checks presence either way.
    pub has_directory: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhrSearchResult {
    pub ehr_id: String,
    pub time_created: Option<String>,
    pub subject_id: Option<String>,
    pub subject_namespace: Option<String>,
    pub is_modifiable: Option<bool>,
    pub is_queryable: Option<bool>,
    pub system_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhrSearchResponse {
    pub results: Vec<EhrSearchResult>,
    pub total: usize,
    pub limit_reached: bool,
}

/// Escape a string value for safe interpolation into AQL single-quoted literals.
/// AQL escapes with a backslash; EHRBase rejects a doubled quote ('').
fn escape_aql_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'")
}

/// Escape `value` so an AQL `LIKE` pattern matches it literally. AQL's
/// wildcards are `*` and `?`, not SQL's `%` and `_`. The result still needs
/// `escape_aql_string`.
fn escape_aql_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('*', "\\*")
        .replace('?', "\\?")
}

/// Row cap shared by every `search_ehrs` search dimension: the single-shot
/// `LIMIT` `build_ehr_search_aql` appends, and the number of matches the
/// `ehr_id_prefix` scanning loop in `search_ehrs` collects before stopping.
const EHR_SEARCH_DISPLAY_LIMIT: usize = 200;

/// Build an AQL query string from the given search criteria, capped at 200
/// rows. Returns an error if no criteria are provided (to prevent
/// full-table scans).
pub fn build_ehr_search_aql(criteria: &EhrSearchCriteria) -> Result<String, String> {
    build_ehr_search_aql_paged(criteria, EHR_SEARCH_DISPLAY_LIMIT, 0)
}

/// Same as `build_ehr_search_aql`, but with an explicit `LIMIT`/`OFFSET`
/// instead of always `LIMIT 200 OFFSET 0`. `search_ehrs` uses this directly
/// to page through the CDR in chunks when scanning for a partial
/// `ehr_id_prefix` match (see its doc comment on `EhrSearchCriteria`).
fn build_ehr_search_aql_paged(
    criteria: &EhrSearchCriteria,
    limit: usize,
    offset: usize,
) -> Result<String, String> {
    // Determine if we need to include COMPOSITION in the FROM clause
    let has_compositions_filter = criteria.has_compositions == Some(true);

    let base = if has_compositions_filter {
        // When filtering for EHRs with compositions, we query compositions
        // and join with EHR_STATUS data. Use DISTINCT to avoid duplicates.
        // This uses the standard pattern: FROM EHR e [archetype_id] CONTAINS COMPOSITION c [archetype_id]
        "\
SELECT DISTINCT \
e/ehr_id/value, \
e/time_created/value, \
e/ehr_status/subject/external_ref/id/value AS subject_id, \
e/ehr_status/subject/external_ref/namespace AS subject_namespace, \
e/ehr_status/is_modifiable AS modifiable, \
e/ehr_status/is_queryable AS queryable, \
e/system_id/value AS system_id, \
e/ehr_status/subject/external_ref/id/scheme AS subject_scheme \
FROM EHR e CONTAINS COMPOSITION c"
    } else {
        // Standard query without composition requirement
        "\
SELECT \
e/ehr_id/value, \
e/time_created/value, \
s/subject/external_ref/id/value AS subject_id, \
s/subject/external_ref/namespace AS subject_namespace, \
s/is_modifiable AS modifiable, \
s/is_queryable AS queryable, \
e/system_id/value AS system_id, \
s/subject/external_ref/id/scheme AS subject_scheme \
FROM EHR e CONTAINS EHR_STATUS s"
    };

    let mut predicates: Vec<String> = Vec::new();

    // Determine the correct path prefix for EHR_STATUS fields
    // When filtering by compositions, we access ehr_status via the EHR object path
    let status_prefix = if has_compositions_filter {
        "e/ehr_status"
    } else {
        "s"
    };

    // A genuine partial ehr_id_prefix can't be a WHERE predicate at all —
    // see the doc comment on `EhrSearchCriteria::ehr_id_prefix` — so it's
    // applied as a scanning post-filter in `search_ehrs` instead. But when
    // the whole value is a full, valid EHR ID, exact equality works fine
    // (confirmed by `get_ehr_detail`'s composition lookup, which already
    // relies on it), so use that instead of falling back to a scan.
    if let Some(ref prefix) = criteria.ehr_id_prefix {
        if let Ok(id) = Uuid::parse_str(prefix.trim()) {
            predicates.push(format!("e/ehr_id/value = '{}'", id));
        }
    }

    if let Some(ref subject_id) = criteria.subject_id {
        predicates.push(format!(
            "{}/subject/external_ref/id/value LIKE '*{}*'",
            status_prefix,
            escape_aql_string(&escape_aql_like(subject_id))
        ));
    }

    if let Some(ref ns) = criteria.subject_namespace {
        let subject_ref = format!("{}/subject/external_ref", status_prefix);
        let ns = escape_aql_string(ns);
        // The second branch finds subjects carrying the placeholder.
        predicates.push(format!(
            "({subject_ref}/namespace = '{ns}' OR ({subject_ref}/namespace = \
             '{PLACEHOLDER_SUBJECT_NAMESPACE}' AND {subject_ref}/id/scheme = '{ns}'))"
        ));
    }

    if let Some(ref sys) = criteria.system_id {
        predicates.push(format!("e/system_id/value = '{}'", escape_aql_string(sys)));
    }

    if let Some(modifiable) = criteria.modifiable {
        predicates.push(format!("{}/is_modifiable = {}", status_prefix, modifiable));
    }

    if let Some(has_comp) = criteria.has_compositions {
        if !has_comp {
            // For has_compositions:false, AQL doesn't provide a clean way to express "no compositions"
            // The best approach is to use a workaround: count compositions and filter where count = 0
            // However, this requires a complex subquery that may not be supported by all CDRs
            // For now, we'll document this as unsupported and suggest using the inverse search
            return Err(
                "hasCompositions:false is not currently supported due to AQL limitations. \
                 To find EHRs with compositions, use hasCompositions:true instead."
                    .to_string(),
            );
        }
        // For has_compositions:true, the FROM clause already includes COMPOSITION c,
        // so we don't need an additional predicate
    }

    // Date handling: created_on takes precedence over created_before/created_after
    // NOTE: EHRBase does not support filtering on e/time_created in WHERE clauses
    // This is a known AQL limitation - EHR-level attributes cannot be used in predicates
    if criteria.created_on.is_some()
        || criteria.created_before.is_some()
        || criteria.created_after.is_some()
    {
        return Err(
            "Date filters (created-on, created-before, created-after) are not currently supported \
             due to EHRBase limitations. EHR-level attributes like time_created cannot be used in \
             WHERE clauses. Use the paginated list view and sort by creation date instead."
                .to_string(),
        );
    }

    // Check if any criteria was provided (either predicates, has_compositions:true,
    // or has_directory/ehr_id_prefix — neither of those ever adds a predicate since
    // both are applied as post-filters in `search_ehrs`, but they're still real
    // criteria the user asked for).
    if predicates.is_empty()
        && !has_compositions_filter
        && criteria.has_directory.is_none()
        && criteria.ehr_id_prefix.is_none()
    {
        return Err("At least one search criterion must be provided".to_string());
    }

    // Build the final query
    if predicates.is_empty() {
        // Only has_compositions:true, no WHERE clause needed
        Ok(format!("{} LIMIT {} OFFSET {}", base, limit, offset))
    } else {
        let where_clause = predicates.join(" AND ");
        Ok(format!(
            "{} WHERE {} LIMIT {} OFFSET {}",
            base, where_clause, limit, offset
        ))
    }
}

/// Filters `results` down to only the EHRs whose `ehr_id` starts with
/// `prefix` (case-sensitive, matching the case-sensitive semantics an AQL
/// `LIKE` predicate would have had). Used by `search_ehrs`'s scanning loop
/// for a genuine *partial* `ehr_id_prefix` — see the doc comment on
/// `EhrSearchCriteria::ehr_id_prefix` for why that case has no working
/// WHERE predicate at all (unlike a full EHR ID, which does).
fn filter_by_ehr_id_prefix(results: Vec<EhrSearchResult>, prefix: &str) -> Vec<EhrSearchResult> {
    results
        .into_iter()
        .filter(|r| r.ehr_id.starts_with(prefix))
        .collect()
}

/// Filters `results` down to only the EHRs whose DIRECTORY presence matches
/// `want` (`true` keeps EHRs that have one, `false` keeps EHRs that don't).
///
/// AQL has no path for this — the DIRECTORY is only reachable via its own
/// `GET /ehr/{id}/directory` resource, not a queryable attribute — so this
/// issues one directory fetch per candidate EHR instead, bounded to a modest
/// concurrency so a 200-row result set doesn't fire 200 requests at once.
/// Original ordering is preserved even though the requests complete out of
/// order, so results don't visibly reshuffle between identical searches.
///
/// A fetch failure (auth, transport, a non-404 HTTP error, bad JSON, ...) is
/// *not* treated as "no directory" — that would silently misclassify an EHR
/// we simply couldn't check. Only a confirmed 404 (which `fetch_directory`
/// itself maps to `Ok(None)`) counts as absence; anything else drops that
/// EHR from the result entirely, matching this function's existing
/// best-effort handling of a panicked task below.
async fn filter_by_directory_presence(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    base: &str,
    auth: &AuthMethod,
    results: Vec<EhrSearchResult>,
    want: bool,
) -> Vec<EhrSearchResult> {
    const CONCURRENCY: usize = 8;
    let semaphore = Arc::new(Semaphore::new(CONCURRENCY));
    let mut set = tokio::task::JoinSet::new();

    for (index, result) in results.into_iter().enumerate() {
        let semaphore = semaphore.clone();
        let app = app.clone();
        let client = client.clone();
        let auth = auth.clone();
        let url = build_directory_url(base, &result.ehr_id, None, None);
        set.spawn(async move {
            // Permit is held for the duration of the request; dropped (and the
            // slot freed) when this task completes.
            let _permit = semaphore.acquire_owned().await;
            let directory_result = fetch_directory(&app, &client, &url, &auth).await;
            (index, result, directory_result)
        });
    }

    let mut kept: Vec<(usize, EhrSearchResult)> = Vec::new();
    while let Some(joined) = set.join_next().await {
        // Only a *confirmed* answer counts: Ok(Some(_)) means the EHR has a
        // directory, Ok(None) means fetch_directory saw a real 404 (its own
        // documented way of reporting "no directory set" — not an error).
        // An Err (auth failure, transport error, a non-404 HTTP error, bad
        // JSON, ...) means we genuinely don't know, so that EHR is left out
        // of the filtered list entirely rather than being silently
        // miscounted as "no directory" either way. Likewise, a panicked
        // task is dropped rather than surfaced — its EHR is simply left out
        // of the (already best-effort) filtered list.
        if let Ok((index, result, Ok(directory))) = joined {
            if directory.is_some() == want {
                kept.push((index, result));
            }
        }
    }
    kept.sort_by_key(|(index, _)| *index);
    kept.into_iter().map(|(_, result)| result).collect()
}

/// Parses AQL result rows (each a JSON array in the column order
/// `build_ehr_search_aql`/`build_ehr_search_aql_paged` select) into
/// `EhrSearchResult`s. Shared by `search_ehrs`'s single-query path and its
/// `ehr_id_prefix` scanning loop below.
fn parse_ehr_search_rows(rows: &[Value]) -> Vec<EhrSearchResult> {
    rows.iter()
        .filter_map(|row| {
            let arr = row.as_array()?;
            Some(EhrSearchResult {
                ehr_id: arr.first()?.as_str()?.to_string(),
                time_created: arr.get(1).and_then(|v| v.as_str()).map(String::from),
                subject_id: arr.get(2).and_then(|v| v.as_str()).map(String::from),
                subject_namespace: resolve_subject_namespace(
                    arr.get(3).and_then(|v| v.as_str()).map(String::from),
                    arr.get(7).and_then(|v| v.as_str()).map(String::from),
                ),
                is_modifiable: arr.get(4).and_then(|v| v.as_bool()),
                is_queryable: arr.get(5).and_then(|v| v.as_bool()),
                system_id: arr.get(6).and_then(|v| v.as_str()).map(String::from),
            })
        })
        .collect()
}

/// Fires one AQL query against `url` and returns its `rows` array. Shared by
/// `search_ehrs`'s single-query path and its `ehr_id_prefix` scanning loop.
async fn fetch_aql_rows(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    url: &str,
    auth: &AuthMethod,
    aql: &str,
) -> Result<Vec<Value>, String> {
    let resp = send_instrumented(
        app,
        client,
        make_request(client, reqwest::Method::POST, url, auth)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({ "q": aql })),
    )
    .await?;

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    let body: Value =
        serde_json::from_str(&resp.body).map_err(|e| format!("Failed to parse response: {}", e))?;

    Ok(body
        .get("rows")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default())
}

/// Page size used when scanning for a partial `ehr_id_prefix` match (see
/// `search_ehrs`) — one request per chunk, same size as the single-shot
/// `LIMIT 200` every other search dimension uses.
const EHR_ID_SCAN_CHUNK: usize = 200;

/// Upper bound on how many EHRs `search_ehrs` will scan through looking for
/// partial `ehr_id_prefix` matches before giving up. A *full* EHR ID never
/// needs this — it's matched exactly in one query regardless of how many
/// EHRs exist on the server (see `build_ehr_search_aql_paged`) — but a
/// genuine partial prefix has no working WHERE predicate on EHRBase, so the
/// only option left is to page through the CDR's own default ordering and
/// filter client-side. 2000 is a pragmatic tradeoff: enough to cover most
/// real dev/test CDRs in a handful of requests, while still bounded so a
/// search on a huge, mostly-non-matching CDR doesn't scan indefinitely.
const EHR_ID_SCAN_CAP: usize = 2000;

/// Pages through `fetch_page` (given an offset, returns that page's *raw*
/// row count from the CDR alongside whatever matches the caller found
/// within it — ehr_id prefix, has_directory, or both, already filtered)
/// collecting matches until it has `EHR_SEARCH_DISPLAY_LIMIT` of them, the
/// source runs out of rows (a *raw* page shorter than `chunk_size` means
/// there's nothing left to fetch), or it has scanned `scan_cap` rows —
/// whichever comes first. Returns the matches plus whether the scan stopped
/// *without* exhausting the source — mirroring the other search dimensions'
/// `limit_reached`, which likewise means "refine your search", not "this is
/// exhaustive".
///
/// The raw row count and the filtered match count are deliberately kept
/// separate: the stopping decision must be driven by how many *matches*
/// were found (so a filter that's more selective than ehr_id prefix alone —
/// namely `has_directory`, combined in by `search_ehrs` — doesn't cause an
/// early, wrong stop) while "has the CDR run out of data" must be driven by
/// the *raw* count regardless of how much filtering culled it. Collapsing
/// the two was exactly the bug CodeRabbit caught in review: applying
/// `has_directory` only after this whole scan finished meant a page of 200
/// raw prefix matches with the wrong directory state looked like "done,
/// limit reached" even though the very next page held the real match.
///
/// Kept generic over `fetch_page` — rather than calling `fetch_aql_rows`
/// directly — specifically so this loop (the part that broke on a real
/// EHRBase instance with ~1,500 EHRs: see `search_ehrs` and
/// `EhrSearchCriteria::ehr_id_prefix`) can be unit tested against canned
/// pages, without a live CDR or an HTTP mock.
async fn scan_for_ehr_id_prefix<F, Fut>(
    chunk_size: usize,
    scan_cap: usize,
    mut fetch_page: F,
) -> Result<(Vec<EhrSearchResult>, bool), String>
where
    F: FnMut(usize) -> Fut,
    Fut: std::future::Future<Output = Result<(usize, Vec<EhrSearchResult>), String>>,
{
    let mut matches: Vec<EhrSearchResult> = Vec::new();
    let mut offset = 0usize;
    let mut limit_reached = false;

    loop {
        let (raw_page_len, page_matches) = fetch_page(offset).await?;
        matches.extend(page_matches);

        offset += chunk_size;

        if matches.len() >= EHR_SEARCH_DISPLAY_LIMIT {
            matches.truncate(EHR_SEARCH_DISPLAY_LIMIT);
            limit_reached = true;
            break;
        }
        if raw_page_len < chunk_size {
            // The source ran out of rows before the scan cap — we've now
            // seen everything it has, so no further matches exist.
            break;
        }
        if offset >= scan_cap {
            limit_reached = true;
            break;
        }
    }

    Ok((matches, limit_reached))
}

#[tauri::command]
pub async fn search_ehrs(
    app: tauri::AppHandle,
    server_id: String,
    criteria: EhrSearchCriteria,
) -> Result<EhrSearchResponse, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();
    let url = format!("{}/query/aql", base);

    // A genuine *partial* ehr_id_prefix (i.e. not a full, valid EHR ID) has
    // no working AQL predicate on EHRBase — see the doc comment on
    // `EhrSearchCriteria::ehr_id_prefix` — so it can't just ride along in
    // the single query every other criterion uses. Instead, page through
    // the CDR (still applying whatever other predicates were given) and
    // filter client-side, up to `EHR_ID_SCAN_CAP` rows.
    let partial_ehr_id_prefix = criteria
        .ehr_id_prefix
        .as_deref()
        .filter(|p| Uuid::parse_str(p.trim()).is_err());

    let (results, limit_reached) = if let Some(prefix) = partial_ehr_id_prefix {
        let prefix = prefix.to_string();
        // Applied *inside* the scan loop (per page), not once after it —
        // see `scan_for_ehr_id_prefix`'s doc comment on why folding
        // has_directory in here, rather than post-filtering the scan's
        // final result afterward like the single-query branch below does,
        // is required for correctness once a partial prefix is also
        // scanning multiple pages.
        let want_directory = criteria.has_directory;
        scan_for_ehr_id_prefix(EHR_ID_SCAN_CHUNK, EHR_ID_SCAN_CAP, |offset| {
            // Cloned per page (cheap — AppHandle/Client are Arc-backed, and
            // AuthMethod is already cloned this way elsewhere, e.g.
            // `filter_by_directory_presence` below) so the async block can
            // own everything it needs without moving `app`/`client`/
            // `profile` out from under the rest of `search_ehrs`, which
            // still needs them after the scan completes.
            let aql = build_ehr_search_aql_paged(&criteria, EHR_ID_SCAN_CHUNK, offset);
            let app = app.clone();
            let client = client.clone();
            let url = url.clone();
            let auth = profile.auth_method.clone();
            let base = base.to_string();
            let prefix = prefix.clone();
            async move {
                let rows = fetch_aql_rows(&app, &client, &url, &auth, &aql?).await?;
                let raw_page_len = rows.len();
                let page_matches = filter_by_ehr_id_prefix(parse_ehr_search_rows(&rows), &prefix);
                let page_matches = match want_directory {
                    Some(want) => {
                        filter_by_directory_presence(
                            &app,
                            &client,
                            &base,
                            &auth,
                            page_matches,
                            want,
                        )
                        .await
                    }
                    None => page_matches,
                };
                Ok((raw_page_len, page_matches))
            }
        })
        .await?
    } else {
        let aql = build_ehr_search_aql(&criteria)?;
        let rows = fetch_aql_rows(&app, &client, &url, &profile.auth_method, &aql).await?;
        let results = parse_ehr_search_rows(&rows);

        // `limit_reached` reflects the raw AQL result set (capped at 200
        // rows by the query's own LIMIT) — computed before the directory
        // post-filter so "showing first 200, refine your search" still
        // means what it says even after that filter narrows the count
        // further. Unlike the scanning branch above, there's only ever one
        // page here, so applying has_directory after the fact (rather than
        // inside some loop) can't cause it to miss anything.
        let limit_reached = results.len() >= EHR_SEARCH_DISPLAY_LIMIT;

        let results = if let Some(want_directory) = criteria.has_directory {
            filter_by_directory_presence(
                &app,
                &client,
                base,
                &profile.auth_method,
                results,
                want_directory,
            )
            .await
        } else {
            results
        };

        (results, limit_reached)
    };

    let total = results.len();

    Ok(EhrSearchResponse {
        results,
        total,
        limit_reached,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_ehr_status_ignores_object_refs() {
        let by_ref = serde_json::json!({
            "ehr_status": { "_type": "OBJECT_REF", "type": "EHR_STATUS" }
        });
        assert!(inline_ehr_status(&by_ref).is_none());

        let inline = serde_json::json!({ "ehr_status": { "is_modifiable": false } });
        assert_eq!(
            inline_ehr_status(&inline),
            Some(&serde_json::json!({ "is_modifiable": false }))
        );
    }

    #[test]
    fn test_build_ehr_list_aql_defaults_to_time_created_desc() {
        let aql = build_ehr_list_aql(0, 20, None, None).unwrap();
        assert!(aql.contains("ORDER BY e/time_created/value DESC"));
        assert!(aql.contains("LIMIT 20 OFFSET 0"));
    }

    #[test]
    fn test_build_ehr_list_aql_asc() {
        let aql = build_ehr_list_aql(40, 20, Some("time_created"), Some("asc")).unwrap();
        assert!(aql.contains("ORDER BY e/time_created/value ASC"));
        assert!(aql.contains("LIMIT 20 OFFSET 40"));
    }

    #[test]
    fn test_build_ehr_list_aql_direction_is_case_insensitive() {
        let aql = build_ehr_list_aql(0, 20, Some("ehr_id"), Some("ASC")).unwrap();
        assert!(aql.contains("ORDER BY e/ehr_id/value ASC"));
    }

    #[test]
    fn test_build_ehr_list_aql_sort_by_ehr_id() {
        let aql = build_ehr_list_aql(0, 20, Some("ehr_id"), Some("desc")).unwrap();
        assert!(aql.contains("ORDER BY e/ehr_id/value DESC"));
    }

    #[test]
    fn test_build_ehr_list_aql_sort_by_system_id() {
        let aql = build_ehr_list_aql(0, 20, Some("system_id"), Some("asc")).unwrap();
        assert!(aql.contains("ORDER BY e/system_id/value ASC"));
    }

    #[test]
    fn test_build_ehr_list_aql_appends_ehr_id_tiebreaker_for_other_fields() {
        // A secondary sort key on the unique ehr_id gives ties on the
        // primary field (e.g. several EHRs created in the same instant) a
        // stable, total order across separate paginated queries.
        let aql = build_ehr_list_aql(0, 20, Some("time_created"), Some("desc")).unwrap();
        assert!(aql.contains("ORDER BY e/time_created/value DESC, e/ehr_id/value ASC LIMIT"));

        let aql = build_ehr_list_aql(0, 20, Some("system_id"), Some("asc")).unwrap();
        assert!(aql.contains("ORDER BY e/system_id/value ASC, e/ehr_id/value ASC LIMIT"));
    }

    #[test]
    fn test_build_ehr_list_aql_no_duplicate_tiebreaker_when_sorting_by_ehr_id() {
        // ehr_id is already the (unique) primary key here, so appending it
        // again as a tiebreaker would be redundant.
        let aql = build_ehr_list_aql(0, 20, Some("ehr_id"), Some("asc")).unwrap();
        assert!(aql.contains("ORDER BY e/ehr_id/value ASC LIMIT"));
        assert_eq!(aql.matches("e/ehr_id/value").count(), 2); // SELECT column + ORDER BY, no third occurrence
    }

    #[test]
    fn test_build_ehr_list_aql_unsorted_has_no_order_by() {
        let aql = build_ehr_list_aql_unsorted(40, 20);
        assert!(!aql.to_ascii_uppercase().contains("ORDER BY"));
        assert!(aql.contains("LIMIT 20 OFFSET 40"));
        assert!(aql.contains("SELECT e/ehr_id/value, e/time_created/value, e/system_id/value"));
    }

    #[test]
    fn test_is_order_by_unsupported_matches_confirmed_ehrbase_error() {
        // Actual error body observed from a real EHRBase instance.
        let body = r#"{"error":"Bad Request","message":"Not implemented: ORDER_BY: identified path 'time_created/value' for type EHR not supported"}"#;
        assert!(is_order_by_unsupported(body));
    }

    #[test]
    fn test_is_order_by_unsupported_ignores_unrelated_errors() {
        assert!(!is_order_by_unsupported(
            r#"{"error":"Unauthorized","message":"Invalid credentials"}"#
        ));
        assert!(!is_order_by_unsupported(
            r#"{"error":"Bad Request","message":"malformed AQL query"}"#
        ));
    }

    #[test]
    fn test_split_lookahead_page_reports_has_more_when_extra_row_present() {
        // 21 rows fetched for a `limit` of 20 (the `fetch_limit = limit + 1`
        // case) means there's a 21st EHR beyond this page.
        let rows: Vec<u32> = (0..21).collect();
        let (page, has_more) = split_lookahead_page(rows, 20);
        assert_eq!(page, (0..20).collect::<Vec<u32>>());
        assert!(has_more);
    }

    #[test]
    fn test_split_lookahead_page_no_more_when_last_page_is_short() {
        // Fewer rows than `limit` came back — this is the last page.
        let rows: Vec<u32> = (0..5).collect();
        let (page, has_more) = split_lookahead_page(rows, 20);
        assert_eq!(page, (0..5).collect::<Vec<u32>>());
        assert!(!has_more);
    }

    #[test]
    fn test_split_lookahead_page_no_more_when_exactly_limit_rows_returned() {
        // Exactly `limit` rows came back (no lookahead row) — this is also
        // the last page.
        let rows: Vec<u32> = (0..20).collect();
        let (page, has_more) = split_lookahead_page(rows, 20);
        assert_eq!(page, (0..20).collect::<Vec<u32>>());
        assert!(!has_more);
    }

    #[test]
    fn test_build_ehr_list_aql_rejects_unknown_field() {
        let result = build_ehr_list_aql(0, 20, Some("subject_id"), Some("asc"));
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Unsupported sort field"));
    }

    #[test]
    fn test_build_ehr_list_aql_rejects_unknown_direction() {
        let result = build_ehr_list_aql(0, 20, Some("time_created"), Some("sideways"));
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Unsupported sort direction"));
    }

    fn empty_criteria() -> EhrSearchCriteria {
        EhrSearchCriteria {
            ehr_id_prefix: None,
            subject_id: None,
            subject_namespace: None,
            system_id: None,
            modifiable: None,
            has_compositions: None,
            created_on: None,
            created_before: None,
            created_after: None,
            has_directory: None,
        }
    }

    #[test]
    fn test_empty_criteria_returns_error() {
        let result = build_ehr_search_aql(&empty_criteria());
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .contains("At least one search criterion"));
    }

    #[test]
    fn test_ehr_id_prefix_alone_is_a_valid_criterion_but_not_an_aql_predicate() {
        // ehr_id_prefix can't become a working AQL predicate — EHRBase
        // silently returns zero rows for LIKE on this EHR-level path (see
        // EhrSearchCriteria::ehr_id_prefix) — so it's applied as a
        // post-filter in search_ehrs instead. It must still count as "a
        // criterion was provided" so the query isn't rejected.
        let mut c = empty_criteria();
        c.ehr_id_prefix = Some("fde80e0e".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(!aql.contains("ehr_id/value LIKE"));
        assert!(!aql.contains("WHERE"));
        assert!(aql.contains("LIMIT 200"));
    }

    #[test]
    fn test_ehr_id_prefix_combines_with_other_predicates() {
        let mut c = empty_criteria();
        c.ehr_id_prefix = Some("fde80e0e".to_string());
        c.subject_namespace = Some("patnr".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("s/subject/external_ref/namespace = 'patnr'"));
        // ehr_id_prefix itself never appears as a predicate.
        assert!(!aql.contains("ehr_id/value LIKE"));
    }

    #[test]
    fn test_full_ehr_id_uses_exact_match_predicate() {
        // A full, valid EHR ID *is* filterable — unlike a partial prefix —
        // because exact equality on e/ehr_id/value is confirmed working on
        // EHRBase (see EhrSearchCriteria::ehr_id_prefix's doc comment).
        let mut c = empty_criteria();
        c.ehr_id_prefix = Some("eecf24e0-5ac9-4bfc-b958-475162940444".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("WHERE e/ehr_id/value = 'eecf24e0-5ac9-4bfc-b958-475162940444'"));
        assert!(!aql.contains("LIKE"));
    }

    #[test]
    fn test_full_ehr_id_is_case_and_whitespace_insensitive() {
        // Uuid::parse_str accepts mixed case and the value gets trimmed and
        // re-rendered in canonical (lowercase) form either way.
        let mut c = empty_criteria();
        c.ehr_id_prefix = Some("  EECF24E0-5AC9-4BFC-B958-475162940444  ".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("WHERE e/ehr_id/value = 'eecf24e0-5ac9-4bfc-b958-475162940444'"));
    }

    #[test]
    fn test_full_ehr_id_combines_with_other_predicates() {
        let mut c = empty_criteria();
        c.ehr_id_prefix = Some("eecf24e0-5ac9-4bfc-b958-475162940444".to_string());
        c.subject_namespace = Some("patnr".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("e/ehr_id/value = 'eecf24e0-5ac9-4bfc-b958-475162940444'"));
        assert!(aql.contains("s/subject/external_ref/namespace = 'patnr'"));
        assert!(aql.contains(" AND "));
    }

    #[test]
    fn test_build_ehr_search_aql_paged_uses_given_limit_and_offset() {
        let mut c = empty_criteria();
        c.subject_namespace = Some("patnr".to_string());
        let aql = build_ehr_search_aql_paged(&c, 50, 400).unwrap();
        assert!(aql.contains("LIMIT 50 OFFSET 400"));
        assert!(!aql.contains("LIMIT 200"));
    }

    fn search_result(ehr_id: &str) -> EhrSearchResult {
        EhrSearchResult {
            ehr_id: ehr_id.to_string(),
            time_created: None,
            subject_id: None,
            subject_namespace: None,
            is_modifiable: None,
            is_queryable: None,
            system_id: None,
        }
    }

    #[test]
    fn test_parse_ehr_search_rows() {
        let rows: Vec<Value> = serde_json::from_str(
            r#"[
                ["eecf24e0-5ac9-4bfc-b958-475162940444", "2024-08-30T21:45:33.389606Z", "sub-1", "ns-1", true, false, "local.ehrbase.org"],
                "not-a-row-array-should-be-skipped"
            ]"#,
        )
        .unwrap();
        let results = parse_ehr_search_rows(&rows);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].ehr_id, "eecf24e0-5ac9-4bfc-b958-475162940444");
        assert_eq!(
            results[0].time_created.as_deref(),
            Some("2024-08-30T21:45:33.389606Z")
        );
        assert_eq!(results[0].subject_id.as_deref(), Some("sub-1"));
        assert_eq!(results[0].subject_namespace.as_deref(), Some("ns-1"));
        assert_eq!(results[0].is_modifiable, Some(true));
        assert_eq!(results[0].is_queryable, Some(false));
        assert_eq!(results[0].system_id.as_deref(), Some("local.ehrbase.org"));
    }

    #[test]
    fn test_filter_by_ehr_id_prefix_keeps_matches_only() {
        let results = vec![
            search_result("eecf24e0-5ac9-4bfc-b958-475162940444"),
            search_result("72916ac9-a81c-4bd4-8bee-b173e5ecce77"),
            search_result("eec12345-0000-0000-0000-000000000000"),
        ];
        let filtered = filter_by_ehr_id_prefix(results, "eec");
        assert_eq!(filtered.len(), 2);
        assert!(filtered.iter().all(|r| r.ehr_id.starts_with("eec")));
    }

    #[test]
    fn test_filter_by_ehr_id_prefix_is_case_sensitive() {
        let results = vec![search_result("ABCDEF00-0000-0000-0000-000000000000")];
        let filtered = filter_by_ehr_id_prefix(results, "abc");
        assert!(filtered.is_empty());
    }

    // --- scan_for_ehr_id_prefix ---------------------------------------
    //
    // These are the regression tests for the actual bug reported against a
    // real EHRBase instance: a match sitting beyond the first page was never
    // found because the old implementation only ever looked at one 200-row
    // fetch. Each test below drives `scan_for_ehr_id_prefix` against canned
    // pages (no network, no CDR) so the scanning/stopping logic itself is
    // covered directly, rather than only the AQL string it builds.

    /// Builds a `fetch_page` closure over pre-canned pages, keyed by
    /// `offset / chunk_size` (matching how `scan_for_ehr_id_prefix` calls
    /// it), and counts how many pages were actually requested — so a test
    /// can assert the scan stopped as early as it should have, not just
    /// that it eventually returned the right rows. Applies `filter_by_ehr_id_prefix`
    /// itself, mirroring what `search_ehrs`'s real closure does before
    /// handing a page back to `scan_for_ehr_id_prefix` — the raw page
    /// length returned alongside it is the *unfiltered* page size, exactly
    /// as `search_ehrs` reports it.
    fn paged_fetcher(
        pages: Vec<Vec<EhrSearchResult>>,
        chunk_size: usize,
        prefix: &'static str,
        call_count: std::rc::Rc<std::cell::RefCell<usize>>,
    ) -> impl FnMut(usize) -> std::future::Ready<Result<(usize, Vec<EhrSearchResult>), String>>
    {
        move |offset: usize| {
            *call_count.borrow_mut() += 1;
            let page = pages.get(offset / chunk_size).cloned().unwrap_or_default();
            let raw_len = page.len();
            std::future::ready(Ok((raw_len, filter_by_ehr_id_prefix(page, prefix))))
        }
    }

    #[tokio::test]
    async fn test_scan_for_ehr_id_prefix_finds_match_on_a_later_page() {
        // This is the exact shape of the original bug: the matching EHR
        // isn't on the first page at all.
        let pages = vec![
            vec![search_result("00000000-0000-0000-0000-000000000000")],
            vec![search_result("11111111-0000-0000-0000-000000000000")],
            vec![search_result("eecf24e0-5ac9-4bfc-b958-475162940444")],
        ];
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0));
        let (matches, limit_reached) =
            scan_for_ehr_id_prefix(1, 10, paged_fetcher(pages, 1, "eec", calls.clone()))
                .await
                .unwrap();

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].ehr_id, "eecf24e0-5ac9-4bfc-b958-475162940444");
        assert!(
            !limit_reached,
            "the source wasn't exhausted, so this should not claim a truncated result"
        );
        // 3 pages, then one more empty call that signals "nothing left"
        // (a short/empty page — see the exhaustion test below for the
        // precise semantics); either 3 or 4 calls is fine here, so just
        // check it didn't scan needlessly far past the match.
        assert!(*calls.borrow() <= 4);
    }

    #[tokio::test]
    async fn test_scan_for_ehr_id_prefix_stops_once_display_limit_reached() {
        // A single page with more than EHR_SEARCH_DISPLAY_LIMIT (200)
        // matches should be truncated, and the scan should stop immediately
        // rather than requesting further pages it doesn't need.
        let big_page: Vec<EhrSearchResult> = (0..250)
            .map(|i| search_result(&format!("eec{:05}-0000-0000-0000-000000000000", i)))
            .collect();
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0));
        let (matches, limit_reached) = scan_for_ehr_id_prefix(
            EHR_ID_SCAN_CHUNK,
            EHR_ID_SCAN_CAP,
            paged_fetcher(vec![big_page], EHR_ID_SCAN_CHUNK, "eec", calls.clone()),
        )
        .await
        .unwrap();

        assert_eq!(matches.len(), EHR_SEARCH_DISPLAY_LIMIT);
        assert!(limit_reached);
        assert_eq!(*calls.borrow(), 1);
    }

    #[tokio::test]
    async fn test_scan_for_ehr_id_prefix_stops_when_source_is_exhausted() {
        // A page shorter than chunk_size signals "no more rows" — the scan
        // should stop there rather than requesting another page, and since
        // it genuinely saw everything, limit_reached should be false even
        // though it found nothing.
        let pages = vec![
            vec![search_result("00000000-0000-0000-0000-000000000000"); 3],
            vec![search_result("11111111-0000-0000-0000-000000000000")], // short page: 1 < chunk_size (3)
        ];
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0));
        let (matches, limit_reached) =
            scan_for_ehr_id_prefix(3, 100, paged_fetcher(pages, 3, "zzz", calls.clone()))
                .await
                .unwrap();

        assert!(matches.is_empty());
        assert!(!limit_reached);
        assert_eq!(*calls.borrow(), 2);
    }

    #[tokio::test]
    async fn test_scan_for_ehr_id_prefix_stops_at_scan_cap() {
        // Every page is full (chunk_size rows) and none match, so without a
        // cap this would loop forever. It should give up once it has
        // scanned `scan_cap` rows and report limit_reached, not "no
        // matches, search exhausted".
        let full_non_matching_page =
            vec![search_result("00000000-0000-0000-0000-000000000000"); 10];
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0));
        // Reuse the same page for every offset the fetcher is asked for by
        // ignoring `pages` indexing — build a fetcher directly here instead
        // of via `paged_fetcher`, since every page must be identical and
        // "full" however many times it's requested.
        let calls_for_closure = calls.clone();
        let fetch_page = move |_offset: usize| {
            *calls_for_closure.borrow_mut() += 1;
            let raw_len = full_non_matching_page.len();
            std::future::ready(Ok((
                raw_len,
                filter_by_ehr_id_prefix(full_non_matching_page.clone(), "zzz"),
            )))
        };

        let (matches, limit_reached) = scan_for_ehr_id_prefix(10, 50, fetch_page).await.unwrap();

        assert!(matches.is_empty());
        assert!(limit_reached);
        assert_eq!(*calls.borrow(), 5); // scan_cap / chunk_size
    }

    #[tokio::test]
    async fn test_scan_for_ehr_id_prefix_propagates_fetch_errors() {
        let result = scan_for_ehr_id_prefix(200, 2000, |_offset| {
            std::future::ready(Err("boom".to_string()))
        })
        .await;

        assert_eq!(result.unwrap_err(), "boom");
    }

    #[tokio::test]
    async fn test_scan_for_ehr_id_prefix_does_not_stop_early_on_raw_matches_alone() {
        // Regression test for the has_directory interaction CodeRabbit
        // flagged in review: if the stopping decision were based on raw
        // ehr_id-prefix matches (200 of them) rather than the fully
        // filtered per-page match count, the scan would wrongly stop after
        // page 1 and never see page 2's real match — exactly mirroring
        // "200 EHRs whose ehr_id matches but have the wrong directory
        // state, followed by the one EHR that actually qualifies".
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0));
        let calls_for_closure = calls.clone();
        let fetch_page = move |offset: usize| {
            *calls_for_closure.borrow_mut() += 1;
            // Page 1 (offset 0): 200 raw rows, but the caller's combined
            // filter (ehr_id prefix AND has_directory) rejects all of them
            // — simulating "matched the prefix, wrong directory state".
            // Page 2 (offset 200): a single row that passes every filter.
            let (raw_len, page_matches) = if offset == 0 {
                (200, Vec::new())
            } else {
                (
                    1,
                    vec![search_result("eecf24e0-5ac9-4bfc-b958-475162940444")],
                )
            };
            std::future::ready(Ok((raw_len, page_matches)))
        };

        let (matches, limit_reached) = scan_for_ehr_id_prefix(200, 2000, fetch_page).await.unwrap();

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].ehr_id, "eecf24e0-5ac9-4bfc-b958-475162940444");
        assert!(!limit_reached);
        assert_eq!(*calls.borrow(), 2);
    }

    #[test]
    fn test_subject_id_contains() {
        let mut c = empty_criteria();
        c.subject_id = Some("6f4b5848".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("s/subject/external_ref/id/value LIKE '*6f4b5848*'"));
    }

    #[test]
    fn test_subject_namespace_exact() {
        let mut c = empty_criteria();
        c.subject_namespace = Some("patnr".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("s/subject/external_ref/namespace = 'patnr'"));
    }

    #[test]
    fn test_system_id_exact() {
        let mut c = empty_criteria();
        c.system_id = Some("dev.cistec.io".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("e/system_id/value = 'dev.cistec.io'"));
    }

    #[test]
    fn test_modifiable_true() {
        let mut c = empty_criteria();
        c.modifiable = Some(true);
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("s/is_modifiable = true"));
    }

    #[test]
    fn test_modifiable_false() {
        let mut c = empty_criteria();
        c.modifiable = Some(false);
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("s/is_modifiable = false"));
    }

    #[test]
    fn test_has_compositions_true() {
        let mut c = empty_criteria();
        c.has_compositions = Some(true);
        let aql = build_ehr_search_aql(&c).unwrap();
        // When searching for EHRs with compositions, COMPOSITION is included in FROM clause
        // EHR_STATUS is accessed via path notation (e/ehr_status/...)
        assert!(aql.contains("FROM EHR e CONTAINS COMPOSITION c"));
        assert!(aql.contains("SELECT DISTINCT"));
        assert!(aql.contains("e/ehr_status/"));
    }

    #[test]
    fn test_has_compositions_false() {
        let mut c = empty_criteria();
        c.has_compositions = Some(false);
        let result = build_ehr_search_aql(&c);
        // hasCompositions:false is not currently supported due to AQL limitations
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not currently supported"));
    }

    #[test]
    fn test_created_on() {
        let mut c = empty_criteria();
        c.created_on = Some("2026-03-12".to_string());
        let result = build_ehr_search_aql(&c);
        // Date filters are not supported due to EHRBase limitations
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not currently supported"));
    }

    #[test]
    fn test_created_before() {
        let mut c = empty_criteria();
        c.created_before = Some("2026-03-12".to_string());
        let result = build_ehr_search_aql(&c);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not currently supported"));
    }

    #[test]
    fn test_created_after() {
        let mut c = empty_criteria();
        c.created_after = Some("2026-03-12".to_string());
        let result = build_ehr_search_aql(&c);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not currently supported"));
    }

    #[test]
    fn test_created_before_and_after_range() {
        let mut c = empty_criteria();
        c.created_after = Some("2026-03-01".to_string());
        c.created_before = Some("2026-03-31".to_string());
        let result = build_ehr_search_aql(&c);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not currently supported"));
    }

    #[test]
    fn test_created_on_overrides_before_after() {
        let mut c = empty_criteria();
        c.created_on = Some("2026-03-15".to_string());
        c.created_before = Some("2026-03-31".to_string());
        c.created_after = Some("2026-03-01".to_string());
        let result = build_ehr_search_aql(&c);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not currently supported"));
    }

    #[test]
    fn test_has_directory_true_alone_is_a_valid_criterion() {
        // has_directory can't become an AQL predicate (it's applied as a
        // post-filter in search_ehrs), but it must still count as "a
        // criterion was provided" so the query isn't rejected.
        let mut c = empty_criteria();
        c.has_directory = Some(true);
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("FROM EHR e CONTAINS EHR_STATUS s"));
        assert!(!aql.contains("WHERE"));
        assert!(aql.contains("LIMIT 200"));
    }

    #[test]
    fn test_has_directory_false_alone_is_also_valid() {
        // Unlike has_compositions:false, has_directory:false is supported —
        // the post-filter checks presence either way — so it shouldn't error.
        let mut c = empty_criteria();
        c.has_directory = Some(false);
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(!aql.contains("WHERE"));
    }

    #[test]
    fn test_has_directory_combines_with_other_predicates() {
        let mut c = empty_criteria();
        c.has_directory = Some(true);
        c.subject_namespace = Some("patnr".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("s/subject/external_ref/namespace = 'patnr'"));
        // has_directory itself never appears as a predicate.
        assert!(!aql.to_lowercase().contains("directory"));
    }

    #[test]
    fn test_has_directory_combines_with_has_compositions() {
        let mut c = empty_criteria();
        c.has_directory = Some(true);
        c.has_compositions = Some(true);
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("FROM EHR e CONTAINS COMPOSITION c"));
    }

    #[test]
    fn test_multi_criteria_and() {
        let mut c = empty_criteria();
        c.subject_namespace = Some("patnr".to_string());
        c.modifiable = Some(true);
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("s/subject/external_ref/namespace = 'patnr'"));
        assert!(aql.contains("s/is_modifiable = true"));
        assert!(aql.contains(" AND "));
    }

    #[test]
    fn subject_id_wildcards_are_matched_literally() {
        assert_eq!(
            escape_aql_string(&escape_aql_like(r"a*b?c\d'e")),
            r"a\\*b\\?c\\\\d\'e"
        );
    }

    #[test]
    fn test_escape_single_quotes() {
        let mut c = empty_criteria();
        c.subject_id = Some("O'Brien".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains(r"O\'Brien"));
        assert!(!aql.contains("O'B")); // unescaped single quote should not appear
    }

    #[test]
    fn test_invalid_date_format() {
        let mut c = empty_criteria();
        c.created_on = Some("not-a-date".to_string());
        let result = build_ehr_search_aql(&c);
        // Date filters are not supported, so we get that error instead of validation error
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not currently supported"));
    }

    #[test]
    fn test_build_directory_url_latest() {
        let url = build_directory_url(
            "https://cdr.example.com/rest/openehr/v1",
            "ehr-123",
            None,
            None,
        );
        assert_eq!(
            url,
            "https://cdr.example.com/rest/openehr/v1/ehr/ehr-123/directory"
        );
    }

    #[test]
    fn test_build_directory_url_specific_version() {
        let url = build_directory_url(
            "https://cdr.example.com/rest/openehr/v1",
            "ehr-123",
            Some("uid::system::1"),
            None,
        );
        assert_eq!(
            url,
            "https://cdr.example.com/rest/openehr/v1/ehr/ehr-123/directory/uid::system::1"
        );
    }

    #[test]
    fn test_build_directory_delete_url() {
        let url = build_directory_delete_url(
            "https://cdr.example.com/rest/openehr/v1",
            "ehr-123",
            "uid::system::1",
        );
        assert_eq!(
            url,
            "https://cdr.example.com/rest/openehr/v1/ehr/ehr-123/directory?version_uid=uid%3A%3Asystem%3A%3A1"
        );
    }

    #[test]
    fn test_build_directory_url_at_time() {
        let url = build_directory_url(
            "https://cdr.example.com/rest/openehr/v1",
            "ehr-123",
            None,
            Some("2026-08-25T12:00:00Z"),
        );
        assert_eq!(
            url,
            "https://cdr.example.com/rest/openehr/v1/ehr/ehr-123/directory?version_at_time=2026-08-25T12%3A00%3A00Z"
        );
    }

    #[test]
    fn test_aql_has_correct_select_columns() {
        let mut c = empty_criteria();
        c.ehr_id_prefix = Some("abc".to_string());
        let aql = build_ehr_search_aql(&c).unwrap();
        assert!(aql.contains("e/ehr_id/value"));
        assert!(aql.contains("e/time_created/value"));
        assert!(aql.contains("s/subject/external_ref/id/value AS subject_id"));
        assert!(aql.contains("s/subject/external_ref/namespace AS subject_namespace"));
        assert!(aql.contains("s/is_modifiable AS modifiable"));
        assert!(aql.contains("s/is_queryable AS queryable"));
        assert!(aql.contains("e/system_id/value AS system_id"));
        assert!(aql.contains("FROM EHR e CONTAINS EHR_STATUS s"));
    }

    fn empty_create_ehr_request() -> CreateEhrRequest {
        CreateEhrRequest {
            subject_namespace: None,
            subject_id: None,
            is_queryable: None,
            is_modifiable: None,
            ehr_id: None,
        }
    }

    #[test]
    fn test_ehr_status_includes_archetype_details() {
        // Stricter CDRs (e.g. FerroEHR) reject an EHR_STATUS root without
        // archetype_details, so it must always be present.
        let status = build_ehr_status_json(&empty_create_ehr_request());
        assert_eq!(
            status["archetype_details"]["archetype_id"]["value"],
            "openEHR-EHR-EHR_STATUS.generic.v1"
        );
        assert_eq!(status["archetype_details"]["_type"], "ARCHETYPED");
        assert!(status["archetype_details"]["rm_version"].is_string());
    }

    #[test]
    fn test_ehr_status_defaults_queryable_and_modifiable_true() {
        let status = build_ehr_status_json(&empty_create_ehr_request());
        assert_eq!(status["is_queryable"], true);
        assert_eq!(status["is_modifiable"], true);
        assert_eq!(status["subject"]["_type"], "PARTY_SELF");
        assert!(status["subject"].get("external_ref").is_none());
    }

    #[test]
    fn test_ehr_status_respects_explicit_flags() {
        let mut req = empty_create_ehr_request();
        req.is_queryable = Some(false);
        req.is_modifiable = Some(false);
        let status = build_ehr_status_json(&req);
        assert_eq!(status["is_queryable"], false);
        assert_eq!(status["is_modifiable"], false);
    }

    #[test]
    fn test_ehr_status_with_subject_identity() {
        let mut req = empty_create_ehr_request();
        req.subject_id = Some("Testtest".to_string());
        req.subject_namespace = Some("ch-ahv".to_string());
        let status = build_ehr_status_json(&req);
        let external_ref = &status["subject"]["external_ref"];
        assert_eq!(external_ref["id"]["value"], "Testtest");
        assert_eq!(external_ref["id"]["scheme"], "ch-ahv");
        assert_eq!(external_ref["namespace"], "ch-ahv");
    }

    #[test]
    fn subject_namespace_the_cdr_would_refuse_stays_in_the_scheme() {
        for ns in ["ch.ahv", "2.16.756.5.32", "a=b", "my ns", ""] {
            let external_ref = &build_subject_json("1", ns)["external_ref"];
            assert_eq!(external_ref["namespace"], "external", "{ns}");
            assert_eq!(external_ref["id"]["scheme"], ns);
        }
    }

    #[test]
    fn subject_namespace_falls_back_to_scheme_only_for_placeholders() {
        let resolve = |ns: &str, scheme: &str| {
            resolve_subject_namespace(Some(ns.to_string()), Some(scheme.to_string()))
        };
        assert_eq!(resolve("external", "ch.ahv").as_deref(), Some("ch.ahv"));
        assert_eq!(resolve("patients", "ch.ahv").as_deref(), Some("patients"));
        assert_eq!(resolve_subject_namespace(None, Some("x".to_string())), None);
    }

    // --- EHR_STATUS version fetch / at-time (OEH-47) ---

    #[test]
    fn test_build_ehr_status_url_latest() {
        let url = build_ehr_status_url(
            "https://cdr.example.com/rest/openehr/v1",
            "ehr-123",
            None,
            None,
        );
        assert_eq!(
            url,
            "https://cdr.example.com/rest/openehr/v1/ehr/ehr-123/ehr_status"
        );
    }

    #[test]
    fn test_build_ehr_status_url_specific_version() {
        let url = build_ehr_status_url(
            "https://cdr.example.com/rest/openehr/v1",
            "ehr-123",
            Some("uid::system::1"),
            None,
        );
        assert_eq!(
            url,
            "https://cdr.example.com/rest/openehr/v1/ehr/ehr-123/ehr_status/uid::system::1"
        );
    }

    #[test]
    fn test_build_ehr_status_url_at_time() {
        let url = build_ehr_status_url(
            "https://cdr.example.com/rest/openehr/v1",
            "ehr-123",
            None,
            Some("2026-08-25T12:00:00Z"),
        );
        assert_eq!(
            url,
            "https://cdr.example.com/rest/openehr/v1/ehr/ehr-123/ehr_status?version_at_time=2026-08-25T12%3A00%3A00Z"
        );
    }

    // --- VERSIONED_EHR_STATUS / VERSIONED_DIRECTORY revision history (OEH-47) ---

    #[test]
    fn test_parse_revision_history_full_entry() {
        let body = serde_json::json!([
            {
                "version_id": {"value": "abc123::local.ehrbase.org::1"},
                "preceding_version_uid": null,
                "audits": [
                    {
                        "change_type": {"value": "creation"},
                        "committer": {"name": "Silvia"},
                        "time_committed": {"value": "2026-08-25T10:00:00.000Z"},
                        "description": {"value": "Initial commit"}
                    }
                ]
            }
        ]);
        let entries = parse_revision_history(&body);
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(entry.version_id, "abc123::local.ehrbase.org::1");
        assert!(entry.preceding_version_uid.is_none());
        assert_eq!(
            entry.time_committed.as_deref(),
            Some("2026-08-25T10:00:00.000Z")
        );
        let audit = entry
            .commit_audit
            .as_ref()
            .expect("audit should be present");
        assert_eq!(audit.change_type.as_deref(), Some("creation"));
        assert_eq!(audit.committer_name.as_deref(), Some("Silvia"));
        assert_eq!(audit.description.as_deref(), Some("Initial commit"));
    }

    #[test]
    fn test_parse_revision_history_accepts_items_wrapper() {
        // Some CDRs wrap the array in an `items` field instead of returning
        // it as the response body's top-level array.
        let body = serde_json::json!({
            "items": [
                {"version_id": {"value": "v1"}, "audits": []}
            ]
        });
        let entries = parse_revision_history(&body);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].version_id, "v1");
        assert!(entries[0].commit_audit.is_none());
    }

    #[test]
    fn test_parse_revision_history_empty() {
        let body = serde_json::json!([]);
        assert!(parse_revision_history(&body).is_empty());
    }

    #[test]
    fn test_parse_revision_history_missing_audits() {
        let body = serde_json::json!([
            {"version_id": {"value": "v1"}}
        ]);
        let entries = parse_revision_history(&body);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].commit_audit.is_none());
        assert!(entries[0].time_committed.is_none());
    }
}
