use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::server::{
    create_client, get_profile_by_id, make_request, AuthMethod, ServerProfile, ServerType,
};
use crate::inspector::send_instrumented;

/// Better's template list filtered by tags. Each `tags` entry becomes its own
/// query parameter, which Better ANDs together; `a:1|a:2` inside one entry means
/// either. `None` for other server types: the openEHR REST API has no template
/// tags (ADR-0030). Based on the Better CDR 5.x REST specification; not yet
/// verified against a live server.
fn tag_filter_url(profile: &ServerProfile, tags: &[String]) -> Option<String> {
    let query = tags
        .iter()
        .map(|t| format!("tags={}", urlencoding::encode(t)))
        .collect::<Vec<_>>()
        .join("&");
    better_template_url(profile, &format!("?{}", query))
}

fn template_tags_url(profile: &ServerProfile, template_id: &str) -> Option<String> {
    better_template_url(
        profile,
        &format!("/tags?templateId={}", urlencoding::encode(template_id)),
    )
}

fn better_template_url(profile: &ServerProfile, suffix: &str) -> Option<String> {
    match profile.server_type {
        ServerType::BetterPlatform => Some(format!(
            "{}/rest/v1/template{}",
            profile.server_root(),
            suffix
        )),
        ServerType::Ehrbase | ServerType::FerroEhr | ServerType::Generic => None,
    }
}

/// The `templates` array of Better's template list and tag responses. Both
/// answer 204 with no body when there is nothing to report.
fn parse_better_templates(status: u16, body: &str) -> Result<Vec<Value>, String> {
    if status == 204 {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Value>(body)
        .map_err(|e| format!("Failed to parse templates: {}", e))?
        .get_mut("templates")
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .ok_or_else(|| "Unexpected response: no templates list".to_string())
}

fn template_ids(templates: &[Value]) -> Vec<String> {
    templates
        .iter()
        .filter_map(|t| t.get("templateId")?.as_str().map(String::from))
        .collect()
}

/// Tag name to values, for the first template in the response.
fn first_template_tags(templates: &[Value]) -> BTreeMap<String, Vec<String>> {
    templates
        .first()
        .and_then(|t| t.get("tags")?.as_object())
        .map(|tags| {
            tags.iter()
                .map(|(name, values)| {
                    let values = values
                        .as_array()
                        .map(|vs| {
                            vs.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    (name.clone(), values)
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn fetch_better_templates(
    app: &tauri::AppHandle,
    profile: &ServerProfile,
    url: &str,
) -> Result<Vec<Value>, String> {
    let client = create_client(profile);
    let resp = send_instrumented(
        app,
        &client,
        make_request(&client, reqwest::Method::GET, url, &profile.auth_method)
            .header("Accept", "application/json"),
    )
    .await?;

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    parse_better_templates(resp.status, &resp.body)
}

/// IDs of the templates matching the tag criteria.
#[tauri::command]
pub async fn list_template_ids_by_tags(
    app: tauri::AppHandle,
    server_id: String,
    tags: Vec<String>,
) -> Result<Vec<String>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let url = tag_filter_url(&profile, &tags)
        .ok_or("Template tags are not supported for this server type")?;
    Ok(template_ids(
        &fetch_better_templates(&app, &profile, &url).await?,
    ))
}

#[tauri::command]
pub async fn get_template_tags(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let url = template_tags_url(&profile, &template_id)
        .ok_or("Template tags are not supported for this server type")?;
    Ok(first_template_tags(
        &fetch_better_templates(&app, &profile, &url).await?,
    ))
}

/// Formats the example endpoint is asked for (ITS-REST Definition API `format`).
const EXAMPLE_FORMATS: [&str; 4] = ["JSON", "XML", "FLAT", "STRUCTURED"];
/// Detail levels (ITS-REST Definition API `detail_level`; `required` is the spec default).
const EXAMPLE_DETAIL_LEVELS: [&str; 3] = ["required", "medium", "complete"];
/// Query parameter for input vs output examples on the standard endpoint (ITS-REST
/// Definition API: `type`, `input` by default).
const EXAMPLE_TYPE_PARAM: &str = "type";

/// `Accept` header matching the requested example format. ITS-REST picks the format
/// by media type; the `format` query is sent as well because EHRBase answers it.
/// FerroEHR ignores `format` (FLAT with `application/json` returns canonical JSON)
/// and wants the spec's FLAT media type, which EHRBase doesn't know; the other
/// servers keep `application/json` for FLAT, as the composition form always sent.
fn example_accept(format: &str, server_type: &ServerType) -> &'static str {
    match format {
        "XML" => "application/xml",
        "STRUCTURED" => "application/openehr.wt.structured+json",
        "FLAT" if matches!(server_type, ServerType::FerroEhr) => "application/openehr.wt.flat+json",
        _ => "application/json",
    }
}

/// Standard Definition API example URL. `example_type` (`input`/`output`) is only
/// sent when asked for, so the default request is the one the composition form has
/// always made.
fn standard_example_url(
    api_root: &str,
    template_id: &str,
    format: &str,
    example_type: Option<&str>,
    detail_level: &str,
) -> String {
    let mut url = format!(
        "{}/definition/template/adl1.4/{}/example?format={}&detail_level={}",
        api_root,
        urlencoding::encode(template_id),
        format,
        detail_level
    );
    if let Some(t) = example_type {
        url.push_str(&format!("&{}={}", EXAMPLE_TYPE_PARAM, t));
    }
    url
}

/// Better's own example endpoint, which hangs off the server root. Better takes the
/// input/output choice as `exampleFilter=INPUT|OUTPUT` and has no detail level.
fn better_example_url(
    server_root: &str,
    template_id: &str,
    format: &str,
    example_type: Option<&str>,
) -> String {
    format!(
        "{}/rest/v1/template/{}/example?format={}&exampleFilter={}",
        server_root,
        urlencoding::encode(template_id),
        format,
        example_type.unwrap_or("input").to_uppercase()
    )
}

/// Fetch an example composition for a template, as the raw response body.
///
/// `format` (JSON, XML, FLAT, STRUCTURED), `example_type` (input, output) and
/// `detail_level` (required, medium, complete) are optional. The defaults, FLAT and
/// `medium` with no type, are what the composition form has always requested.
/// `detail_level` defaults to `required` per the Definition API spec, a minimal
/// example; EHRBase ignores that default but stricter CDRs (e.g. FerroEHR) don't, so
/// `medium` is asked for explicitly to get a realistic, committable example.
#[tauri::command]
pub async fn get_template_example(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
    format: Option<String>,
    example_type: Option<String>,
    detail_level: Option<String>,
) -> Result<String, String> {
    let format = format.unwrap_or_else(|| "FLAT".to_string()).to_uppercase();
    if !EXAMPLE_FORMATS.contains(&format.as_str()) {
        return Err(format!("Unsupported example format: {}", format));
    }
    let detail_level = detail_level
        .unwrap_or_else(|| "medium".to_string())
        .to_lowercase();
    if !EXAMPLE_DETAIL_LEVELS.contains(&detail_level.as_str()) {
        return Err(format!("Unsupported detail level: {}", detail_level));
    }
    let example_type = match example_type.map(|t| t.to_lowercase()) {
        None => None,
        Some(t) if t == "input" || t == "output" => Some(t),
        Some(t) => return Err(format!("Unsupported example type: {}", t)),
    };

    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let accept = example_accept(&format, &profile.server_type);

    let url = standard_example_url(
        api_root.as_str(),
        &template_id,
        &format,
        example_type.as_deref(),
        &detail_level,
    );

    let mut resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::GET, &url, &profile.auth_method)
            .header("Accept", accept),
    )
    .await?;

    // Better CDR doesn't implement the standard Definition API `/example`
    // endpoint; it exposes it on its own API instead (`<host>/rest/v1/template/<id>/example`).
    if resp.status == 404 && matches!(profile.server_type, ServerType::BetterPlatform) {
        let better_url = better_example_url(
            &profile.server_root(),
            &template_id,
            &format,
            example_type.as_deref(),
        );
        resp = send_instrumented(
            &app,
            &client,
            make_request(
                &client,
                reqwest::Method::GET,
                &better_url,
                &profile.auth_method,
            )
            .header("Accept", accept),
        )
        .await?;
    }

    if !resp.is_success {
        let said: String = resp.body.trim().chars().take(500).collect();
        return Err(if said.is_empty() {
            format!("Server returned HTTP {}", resp.status)
        } else {
            format!("Server returned HTTP {}: {}", resp.status, said)
        });
    }

    Ok(resp.body)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateSummary {
    pub template_id: String,
    pub concept: Option<String>,
    pub archetype_id: Option<String>,
    pub created_timestamp: Option<String>,
}

/// The URL that lists the ADL 1.4 templates.
///
/// An ADL 1.4 template's version is part of its `template_id` (`vital_signs.v1`,
/// `vital_signs.v2`), so each version is its own template with its own detail route. The
/// ITS-REST `version` filter defaults to "latest only" on a server that follows it, which
/// silently hides the older versions (FerroEHR: "an ABSENT `version` collapses the listing
/// to the latest `.vN` axis of each template; `*` lists every stored version"). EHRbase
/// already lists every version and Better Platform versions templates its own way, so
/// neither gets a parameter nobody has checked them against; FerroEHR and a generic
/// spec-following server are asked for all versions.
fn template_list_url(profile: &ServerProfile, api_root: &str) -> String {
    let url = format!("{}/definition/template/adl1.4", api_root);
    match profile.server_type {
        ServerType::FerroEhr | ServerType::Generic => format!("{}?version=*", url),
        ServerType::Ehrbase | ServerType::BetterPlatform => url,
    }
}

#[tauri::command]
pub async fn list_templates(
    app: tauri::AppHandle,
    server_id: String,
) -> Result<Vec<TemplateSummary>, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = template_list_url(&profile, base);

    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::GET, &url, &profile.auth_method)
            .header("Accept", "application/json"),
    )
    .await?;

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    let body: Value = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Failed to parse templates: {}", e))?;

    let templates = match body {
        Value::Array(arr) => arr
            .iter()
            .map(|item| TemplateSummary {
                template_id: item
                    .get("template_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                concept: item
                    .get("concept")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                archetype_id: item
                    .get("archetype_id")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                created_timestamp: item
                    .get("created_timestamp")
                    .and_then(|v| v.as_str())
                    .map(String::from),
            })
            .collect(),
        _ => Vec::new(),
    };

    Ok(templates)
}

#[tauri::command]
pub async fn get_web_template(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
) -> Result<Value, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = format!(
        "{}/definition/template/adl1.4/{}",
        base,
        urlencoding::encode(&template_id)
    );

    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::GET, &url, &profile.auth_method)
            .header("Accept", "application/openehr.wt+json"),
    )
    .await?;

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    serde_json::from_str(&resp.body).map_err(|e| format!("Failed to parse web template: {}", e))
}

#[tauri::command]
pub async fn get_template_opt(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
) -> Result<String, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();

    let url = format!(
        "{}/definition/template/adl1.4/{}",
        base,
        urlencoding::encode(&template_id)
    );

    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::GET, &url, &profile.auth_method)
            .header("Accept", "application/xml"),
    )
    .await?;

    if !resp.is_success {
        return Err(format!(
            "Server returned HTTP {}: {}",
            resp.status, resp.body
        ));
    }

    Ok(resp.body)
}

/// Local part of a possibly namespace-prefixed XML name (`o:template_id` -> `template_id`).
fn local_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// Extract the template ID (`<template_id><value>…</value></template_id>`) from OPT XML.
///
/// Accepts namespace-prefixed elements and reads the whole `<value>` content, so
/// IDs split across text, entity/character references and CDATA are returned intact.
fn extract_template_id(opt_xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(opt_xml);
    let mut in_template_id = false;
    let mut in_value = false;
    let mut id = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.name();
                let name = local_name(name.as_ref());
                if name == "template_id" {
                    in_template_id = true;
                } else if in_template_id && name == "value" {
                    in_value = true;
                }
            }
            Ok(Event::Text(e)) if in_value => {
                let text = e.xml10_content();
                id.push_str(&unescape(&text).ok()?);
            }
            Ok(Event::CData(e)) if in_value => id.push_str(&e.xml10_content()),
            Ok(Event::GeneralRef(e)) if in_value => {
                if let Ok(Some(c)) = e.resolve_char_ref() {
                    id.push(c);
                } else {
                    let entity = format!("&{};", e.into_inner());
                    id.push_str(&unescape(&entity).ok()?);
                }
            }
            Ok(Event::End(e)) if in_value => {
                let name = e.name();
                if local_name(name.as_ref()) == "value" {
                    let id = id.trim().to_string();
                    return if id.is_empty() { None } else { Some(id) };
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

/// Template ID of an OPT, exactly as `upload_template` extracts it for an overwrite.
///
/// The overwrite confirmation shows this value, so what the user confirms is by
/// construction the template that the PUT targets (`None` if it can't be read).
#[tauri::command]
pub fn parse_opt_template_id(opt_xml: String) -> Option<String> {
    extract_template_id(&opt_xml)
}

/// URL of EHRbase's Admin API endpoint that replaces an existing template.
fn ehrbase_admin_template_url(base_url: &str, template_id: &str) -> String {
    format!(
        "{}/rest/admin/template/{}",
        base_url.trim_end_matches('/'),
        urlencoding::encode(template_id)
    )
}

/// Where, and with which credentials, to overwrite an existing template, if this
/// server type can do it at all.
///
/// The openEHR REST API only defines POST for templates (a duplicate is rejected
/// with 409), so replacing one is vendor-specific (ADR-0030). EHRbase offers
/// `PUT /rest/admin/template/{template_id}` in its Admin API, mounted beside the
/// openEHR root and needing the admin role. Other server types return `None`
/// rather than a guessed request.
fn overwrite_target(profile: &ServerProfile, template_id: &str) -> Option<(String, AuthMethod)> {
    match profile.server_type {
        ServerType::Ehrbase => {
            let auth = profile
                .admin_auth_method
                .as_ref()
                .unwrap_or(&profile.auth_method);
            Some((
                ehrbase_admin_template_url(&profile.server_root(), template_id),
                auth.clone(),
            ))
        }
        _ => None,
    }
}

/// Explain a refused EHRbase template overwrite (statuses from its Admin API docs).
fn ehrbase_overwrite_error(status: u16, body: &str) -> String {
    let reason = match status {
        401 => "the server rejected the credentials; overwriting uses the admin credentials of the server profile",
        403 => "the account needs the EHRbase admin role; add admin credentials to the server profile",
        404 => "EHRbase did not find the template, or its Admin API is not enabled; if this server is not EHRbase, check the server type in its profile",
        422 => "EHRbase cannot replace a template that is used by at least one composition",
        _ => return format!("Overwrite failed (HTTP {}): {}", status, body),
    };
    // Keep what the server said: it tells "no such route" apart from "no such template".
    let said: String = body.trim().chars().take(200).collect();
    if said.is_empty() {
        format!("Overwrite failed (HTTP {}): {}", status, reason)
    } else {
        format!(
            "Overwrite failed (HTTP {}): {}. Server said: {}",
            status, reason, said
        )
    }
}

/// Where, and with which credentials, to delete a template, if this server type
/// offers a delete route at all.
///
/// The openEHR REST API has no template delete, so this is vendor-specific
/// (ADR-0030). EHRbase: `DELETE {server_root}/rest/admin/template/{id}` (202). FerroEHR:
/// `DELETE {server_root}/rest/extensions/v1/admin/template/{id}`, in its extensions API
/// (EHR deletion, by contrast, is under the openEHR root). Both need the admin API
/// enabled and an admin account. Other types return `None` rather than a
/// guessed request. Better Platform: `DELETE {server_root}/admin/rest/v1/templates/{id}`
/// (204, removes all versions).
fn delete_target(profile: &ServerProfile, template_id: &str) -> Option<(String, AuthMethod)> {
    let auth = profile
        .admin_auth_method
        .as_ref()
        .unwrap_or(&profile.auth_method)
        .clone();
    match profile.server_type {
        ServerType::Ehrbase => Some((
            ehrbase_admin_template_url(&profile.server_root(), template_id),
            auth,
        )),
        ServerType::FerroEhr => Some((
            format!(
                "{}/admin/template/{}",
                profile.ferroehr_extensions_root(),
                urlencoding::encode(template_id)
            ),
            auth,
        )),
        // Better's admin API removes all versions of the template ID. How the admin
        // routes are prefixed on a deployed server is still to be verified (OEH-132).
        ServerType::BetterPlatform => Some((
            format!(
                "{}/admin/rest/v1/templates/{}",
                profile.server_root().trim_end_matches('/'),
                urlencoding::encode(template_id)
            ),
            auth,
        )),
        _ => None,
    }
}

/// Explain a refused template deletion.
fn delete_template_error(status: u16, body: &str) -> String {
    let reason = match status {
        401 => "the server rejected the credentials; deleting uses the admin credentials of the server profile",
        403 => "the account needs admin rights; add admin credentials to the server profile",
        404 => "the server did not find the template, or its Admin API is not enabled",
        409 | 422 => "the template is still used by at least one composition, so it can't be deleted",
        _ => return format!("Delete failed (HTTP {}): {}", status, body),
    };
    let said: String = body.trim().chars().take(200).collect();
    if said.is_empty() {
        format!("Delete failed (HTTP {}): {}", status, reason)
    } else {
        format!(
            "Delete failed (HTTP {}): {}. Server said: {}",
            status, reason, said
        )
    }
}

/// Permanently delete a template through the vendor admin API (see `delete_target`).
#[tauri::command]
pub async fn delete_template(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
) -> Result<String, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let (url, auth) = delete_target(&profile, &template_id)
        .ok_or_else(|| "Deleting templates is not supported for this server type".to_string())?;
    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, reqwest::Method::DELETE, &url, &auth),
    )
    .await?;
    if resp.is_success {
        Ok(format!("Template {} deleted", template_id))
    } else {
        Err(delete_template_error(resp.status, &resp.body))
    }
}

/// Where to retire or unretire a template (`action` is `"retire"` or `"unretire"`), if this
/// server type can. Better Platform only: `PUT {server_root}/admin/rest/v1/templates/{id}/{action}`
/// (204). A retired template stays on the server but is no longer active, a gentler
/// alternative to deleting every version; unretire reverses it. Admin credentials, falling
/// back to the normal ones. Other types return `None` (nothing verified; EHRbase and
/// FerroEHR document no retire).
fn retire_target(
    profile: &ServerProfile,
    template_id: &str,
    action: &str,
) -> Option<(String, AuthMethod)> {
    match profile.server_type {
        ServerType::BetterPlatform => Some((
            format!(
                "{}/admin/rest/v1/templates/{}/{}",
                profile.server_root().trim_end_matches('/'),
                urlencoding::encode(template_id),
                action
            ),
            profile
                .admin_auth_method
                .as_ref()
                .unwrap_or(&profile.auth_method)
                .clone(),
        )),
        _ => None,
    }
}

/// Explain a refused retire (`unretire = false`) or unretire (`true`).
fn retire_template_error(unretire: bool, status: u16, body: &str) -> String {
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
        _ => return format!("{} failed (HTTP {}): {}", verb, status, body),
    };
    let said: String = body.trim().chars().take(200).collect();
    if said.is_empty() {
        format!("{} failed (HTTP {}): {}", verb, status, reason)
    } else {
        format!(
            "{} failed (HTTP {}): {}. Server said: {}",
            verb, status, reason, said
        )
    }
}

async fn set_template_retired(
    app: &tauri::AppHandle,
    server_id: &str,
    template_id: &str,
    unretire: bool,
) -> Result<String, String> {
    let profile = get_profile_by_id(server_id)?;
    let client = create_client(&profile);
    let action = if unretire { "unretire" } else { "retire" };
    let (url, auth) = retire_target(&profile, template_id, action)
        .ok_or_else(|| format!("Cannot {action} templates on this server type"))?;
    let resp = send_instrumented(
        app,
        &client,
        make_request(&client, reqwest::Method::PUT, &url, &auth),
    )
    .await?;
    if resp.is_success {
        Ok(format!("Template {} {}d", template_id, action))
    } else {
        Err(retire_template_error(unretire, resp.status, &resp.body))
    }
}

/// Retire a template through the vendor admin API (see `retire_target`).
#[tauri::command]
pub async fn retire_template(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
) -> Result<String, String> {
    set_template_retired(&app, &server_id, &template_id, false).await
}

/// Reverse a retirement (see `retire_target`).
#[tauri::command]
pub async fn unretire_template(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
) -> Result<String, String> {
    set_template_retired(&app, &server_id, &template_id, true).await
}

/// Upload an OPT. A duplicate template ID is rejected by the server (HTTP 409).
/// With `overwrite = true` the existing template is replaced instead, which only
/// works on server types that offer a way to do that (see `overwrite_target`).
#[tauri::command]
pub async fn upload_template(
    app: tauri::AppHandle,
    server_id: String,
    opt_xml: String,
    overwrite: Option<bool>,
) -> Result<String, String> {
    let profile = get_profile_by_id(&server_id)?;
    let client = create_client(&profile);
    let api_root = profile.api_root();
    let base = api_root.as_str();
    let overwrite = overwrite.unwrap_or(false);

    let (method, url, auth) = if overwrite {
        let template_id = extract_template_id(&opt_xml)
            .ok_or_else(|| "Could not find a template ID in the OPT file".to_string())?;
        let (url, auth) = overwrite_target(&profile, &template_id).ok_or_else(|| {
            "Overwriting an existing template is not supported for this server type".to_string()
        })?;
        (reqwest::Method::PUT, url, auth)
    } else {
        (
            reqwest::Method::POST,
            format!("{}/definition/template/adl1.4", base),
            profile.auth_method.clone(),
        )
    };

    let resp = send_instrumented(
        &app,
        &client,
        make_request(&client, method, &url, &auth)
            .header("Content-Type", "application/xml")
            .body(opt_xml),
    )
    .await?;

    if resp.is_success || resp.status == 201 || resp.status == 204 {
        Ok(format!(
            "Template {} successfully (HTTP {})",
            if overwrite { "overwritten" } else { "uploaded" },
            resp.status
        ))
    } else if overwrite {
        Err(ehrbase_overwrite_error(resp.status, &resp.body))
    } else {
        Err(format!(
            "Upload failed (HTTP {}): {}",
            resp.status, resp.body
        ))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermBinding {
    pub terminology: String,
    pub code: String,
    pub node_id: String,
}

/// Normalise term binding codes from OPT format to clean (terminology_id, code) pairs.
///
/// Handles:
/// - `[SNOMED-CT(2003)::364090009]` → `("SNOMED-CT", "364090009")`
/// - `[SNOMED-CT::364090009]` → `("SNOMED-CT", "364090009")`
/// - `364090009` → `("", "364090009")` (bare code, no terminology ID)
fn normalise_term_code(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    let stripped = trimmed.trim_start_matches('[').trim_end_matches(']');

    if let Some((terminology_part, code)) = stripped.split_once("::") {
        // Remove version qualifier: SNOMED-CT(2003) → SNOMED-CT
        let terminology_id = terminology_part
            .split('(')
            .next()
            .unwrap_or(terminology_part)
            .to_string();
        (terminology_id, code.to_string())
    } else {
        // No delimiter → bare code
        (String::new(), stripped.to_string())
    }
}

/// Parse term_bindings from OPT XML.
/// Returns a list of TermBinding structs extracted from <term_bindings> elements.
fn parse_term_bindings(opt_xml: &str) -> Vec<TermBinding> {
    let mut bindings = Vec::new();
    let mut reader = Reader::from_str(opt_xml);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut current_terminology = String::new();
    let mut in_term_bindings = false;
    let mut in_items = false;
    let mut current_code = String::new();
    let mut current_node_id = String::new();
    let mut current_tag = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = e.name().as_ref().to_string();
                current_tag = tag.clone();

                if tag == "term_bindings" {
                    in_term_bindings = true;
                    // Extract terminology attribute
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == "terminology" {
                            current_terminology = attr.value.to_string();
                        }
                    }
                } else if in_term_bindings && tag == "items" {
                    in_items = true;
                    current_code.clear();
                    current_node_id.clear();
                    // Extract code attribute if present
                    for attr in e.attributes().flatten() {
                        let key = attr.key.as_ref().to_string();
                        if key == "code" {
                            current_node_id = attr.value.to_string();
                        }
                    }
                }
            }
            Ok(Event::Text(e)) if in_items && current_tag == "code_string" => {
                let text = e.xml10_content();
                current_code = unescape(&text).unwrap_or_default().into_owned();
            }
            Ok(Event::End(e)) => {
                let tag = e.name().as_ref().to_string();
                if tag == "term_bindings" {
                    in_term_bindings = false;
                    current_terminology.clear();
                } else if tag == "items" && in_items {
                    if !current_code.is_empty() {
                        // Normalise the code before storing
                        let (normalised_terminology, normalised_code) =
                            normalise_term_code(&current_code);

                        // Use the normalised terminology if available, otherwise use the current_terminology from the attribute
                        let final_terminology = if !normalised_terminology.is_empty() {
                            normalised_terminology
                        } else {
                            current_terminology.clone()
                        };

                        bindings.push(TermBinding {
                            terminology: final_terminology,
                            code: normalised_code,
                            node_id: current_node_id.clone(),
                        });
                    }
                    in_items = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    bindings
}

#[tauri::command]
pub async fn get_term_bindings(
    app: tauri::AppHandle,
    server_id: String,
    template_id: String,
) -> Result<Vec<TermBinding>, String> {
    // Fetch OPT XML first
    let opt_xml = get_template_opt(app, server_id, template_id).await?;
    Ok(parse_term_bindings(&opt_xml))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalise_term_code_bare_code() {
        let (terminology, code) = normalise_term_code("364090009");
        assert_eq!(terminology, "");
        assert_eq!(code, "364090009");
    }

    #[test]
    fn test_normalise_term_code_snomed_unversioned() {
        let (terminology, code) = normalise_term_code("[SNOMED-CT::364090009]");
        assert_eq!(terminology, "SNOMED-CT");
        assert_eq!(code, "364090009");
    }

    #[test]
    fn test_normalise_term_code_snomed_versioned() {
        let (terminology, code) = normalise_term_code("[SNOMED-CT(2003)::364090009]");
        assert_eq!(terminology, "SNOMED-CT");
        assert_eq!(code, "364090009");
    }

    #[test]
    fn test_normalise_term_code_loinc() {
        let (terminology, code) = normalise_term_code("[LOINC::8867-4]");
        assert_eq!(terminology, "LOINC");
        assert_eq!(code, "8867-4");
    }

    #[test]
    fn test_normalise_term_code_icd10() {
        let (terminology, code) = normalise_term_code("[ICD-10::A41.9]");
        assert_eq!(terminology, "ICD-10");
        assert_eq!(code, "A41.9");
    }

    #[test]
    fn test_normalise_term_code_with_whitespace() {
        let (terminology, code) = normalise_term_code("  [SNOMED-CT::364090009]  ");
        assert_eq!(terminology, "SNOMED-CT");
        assert_eq!(code, "364090009");
    }

    #[test]
    fn test_parse_term_bindings_with_bracketed_codes() {
        let opt_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<template xmlns="http://schemas.openehr.org/v1">
    <term_bindings terminology="SNOMED-CT">
        <items code="at0000">
            <code_string>[SNOMED-CT(2003)::364090009]</code_string>
        </items>
        <items code="at0001">
            <code_string>[SNOMED-CT::91302008]</code_string>
        </items>
    </term_bindings>
    <term_bindings terminology="LOINC">
        <items code="at0002">
            <code_string>[LOINC::8867-4]</code_string>
        </items>
    </term_bindings>
    <term_bindings terminology="ICD-10">
        <items code="at0003">
            <code_string>A41.9</code_string>
        </items>
    </term_bindings>
</template>
"#;

        let bindings = parse_term_bindings(opt_xml);

        assert_eq!(bindings.len(), 4);

        // First binding: versioned SNOMED-CT
        assert_eq!(bindings[0].terminology, "SNOMED-CT");
        assert_eq!(bindings[0].code, "364090009");
        assert_eq!(bindings[0].node_id, "at0000");

        // Second binding: unversioned SNOMED-CT
        assert_eq!(bindings[1].terminology, "SNOMED-CT");
        assert_eq!(bindings[1].code, "91302008");
        assert_eq!(bindings[1].node_id, "at0001");

        // Third binding: LOINC
        assert_eq!(bindings[2].terminology, "LOINC");
        assert_eq!(bindings[2].code, "8867-4");
        assert_eq!(bindings[2].node_id, "at0002");

        // Fourth binding: bare code (should use terminology from attribute)
        assert_eq!(bindings[3].terminology, "ICD-10");
        assert_eq!(bindings[3].code, "A41.9");
        assert_eq!(bindings[3].node_id, "at0003");
    }
}

#[cfg(test)]
mod extract_template_id_tests {
    use super::{
        delete_template_error, ehrbase_admin_template_url, ehrbase_overwrite_error,
        extract_template_id, retire_template_error,
    };

    #[test]
    fn retire_errors_explain_the_statuses() {
        assert!(retire_template_error(false, 403, "").contains("admin rights"));
        assert!(retire_template_error(false, 401, "").contains("credentials"));
        assert!(retire_template_error(false, 404, "").contains("did not find"));
        assert!(retire_template_error(false, 409, "").contains("already retired"));
        assert!(retire_template_error(true, 409, "").contains("not retired"));
        assert!(retire_template_error(true, 401, "").contains("unretiring"));
        assert_eq!(
            retire_template_error(false, 500, "boom"),
            "Retire failed (HTTP 500): boom"
        );
        assert_eq!(
            retire_template_error(true, 500, "boom"),
            "Unretire failed (HTTP 500): boom"
        );
    }

    #[test]
    fn delete_errors_explain_the_statuses() {
        assert!(delete_template_error(403, "").contains("admin rights"));
        assert!(delete_template_error(401, "").contains("credentials"));
        assert!(delete_template_error(404, "").contains("did not find"));
        assert!(delete_template_error(422, "").contains("used by at least one composition"));
        assert!(delete_template_error(409, "").contains("used by at least one composition"));
        assert_eq!(
            delete_template_error(500, "boom"),
            "Delete failed (HTTP 500): boom"
        );
    }

    #[test]
    fn extracts_template_id() {
        let xml = r#"<template xmlns="http://schemas.openehr.org/v1"><language><code_string>en</code_string></language><template_id><value>vital_signs.v1</value></template_id></template>"#;
        assert_eq!(extract_template_id(xml).as_deref(), Some("vital_signs.v1"));
    }

    #[test]
    fn extracts_namespace_prefixed_template_id() {
        let xml = r#"<o:template xmlns:o="http://schemas.openehr.org/v1"><o:template_id><o:value>ns.v1</o:value></o:template_id></o:template>"#;
        assert_eq!(extract_template_id(xml).as_deref(), Some("ns.v1"));
    }

    #[test]
    fn extracts_template_id_with_entities_cdata_and_whitespace() {
        let entity = "<template><template_id><value>A&amp;B</value></template_id></template>";
        assert_eq!(extract_template_id(entity).as_deref(), Some("A&B"));
        let numeric = "<template><template_id><value>&#65;BC</value></template_id></template>";
        assert_eq!(extract_template_id(numeric).as_deref(), Some("ABC"));
        let cdata =
            "<template><template_id><value><![CDATA[cd.v2]]></value></template_id></template>";
        assert_eq!(extract_template_id(cdata).as_deref(), Some("cd.v2"));
        let spaced =
            "<template><template_id>\n  <value>  s.v1 \n</value>\n</template_id></template>";
        assert_eq!(extract_template_id(spaced).as_deref(), Some("s.v1"));
    }

    #[test]
    fn ignores_template_id_lookalikes_in_comments_and_cdata() {
        let comment = "<!-- <template_id><value>example.v1</value></template_id> --><template><template_id><value>live.v1</value></template_id></template>";
        assert_eq!(extract_template_id(comment).as_deref(), Some("live.v1"));
        let cdata = "<template><language><code_string><![CDATA[<template_id><value>example.v1</value></template_id>]]></code_string></language><template_id><value>live.v1</value></template_id></template>";
        assert_eq!(extract_template_id(cdata).as_deref(), Some("live.v1"));
    }

    #[test]
    fn ehrbase_admin_template_url_sits_beside_the_openehr_root() {
        assert_eq!(
            ehrbase_admin_template_url("http://localhost:8080/ehrbase/", "vital signs.v1"),
            "http://localhost:8080/ehrbase/rest/admin/template/vital%20signs.v1"
        );
    }

    #[test]
    fn ehrbase_overwrite_errors_explain_the_admin_api_statuses() {
        assert!(ehrbase_overwrite_error(403, "x").contains("admin role"));
        assert!(ehrbase_overwrite_error(401, "x").contains("credentials"));
        let not_found = ehrbase_overwrite_error(404, "x");
        assert!(not_found.contains("Admin API is not enabled"));
        assert!(not_found.contains("server type"));
        assert!(ehrbase_overwrite_error(422, "x").contains("used by at least one composition"));
        let routing =
            ehrbase_overwrite_error(404, r#"{"detail":"no resource is served at this path"}"#);
        assert!(
            routing.contains("Server said: {\"detail\":\"no resource is served at this path\"}")
        );
        assert!(!ehrbase_overwrite_error(403, "  ").contains("Server said"));
        assert_eq!(
            ehrbase_overwrite_error(500, "boom"),
            "Overwrite failed (HTTP 500): boom"
        );
    }

    #[test]
    fn returns_none_without_template_id() {
        assert_eq!(extract_template_id("<template></template>"), None);
    }
}

#[cfg(test)]
mod template_tag_tests {
    use super::*;

    fn tagged_profile(server_type: ServerType) -> ServerProfile {
        ServerProfile {
            id: "p".to_string(),
            name: "p".to_string(),
            base_url: "https://cdr.example.com/ehr/".to_string(),
            server_type,
            auth_method: AuthMethod::None,
            admin_auth_method: None,
            terminology_url: None,
            api_path_prefix: None,
            is_default: false,
        }
    }

    #[test]
    fn template_list_asks_version_aware_servers_for_every_version() {
        let url = |t: ServerType| {
            let p = tagged_profile(t);
            template_list_url(&p, &p.api_root())
        };
        let base = "https://cdr.example.com/ehr/rest/openehr/v1/definition/template/adl1.4";
        assert_eq!(url(ServerType::FerroEhr), format!("{base}?version=*"));
        assert_eq!(url(ServerType::Generic), format!("{base}?version=*"));
        // Already list every version (EHRbase) or version their own way (Better).
        assert_eq!(url(ServerType::Ehrbase), base);
        assert_eq!(url(ServerType::BetterPlatform), base);
    }

    #[test]
    fn ferroehr_deletes_templates_through_the_extensions_api() {
        let mut p = tagged_profile(ServerType::FerroEhr);
        p.base_url = "https://sandbox.ferroehr.eu/ferroehr/".to_string();
        let (url, _) = delete_target(&p, "vital signs.v1").unwrap();
        assert_eq!(
            url,
            "https://sandbox.ferroehr.eu/ferroehr/rest/extensions/v1/admin/template/vital%20signs.v1"
        );
        // A custom openEHR prefix does not move the extensions API.
        p.api_path_prefix = Some("/openehr/v1".to_string());
        let (url, _) = delete_target(&p, "t.v1").unwrap();
        assert!(url.starts_with("https://sandbox.ferroehr.eu/ferroehr/rest/extensions/v1/admin/"));
    }

    #[test]
    fn tag_urls_exist_for_better_only() {
        let better = tagged_profile(ServerType::BetterPlatform);
        let tags = ["ward:icu|ward:er".to_string(), "wound".to_string()];
        assert_eq!(
            tag_filter_url(&better, &tags).as_deref(),
            Some("https://cdr.example.com/ehr/rest/v1/template?tags=ward%3Aicu%7Cward%3Aer&tags=wound")
        );
        assert_eq!(
            template_tags_url(&better, "Vital Signs").as_deref(),
            Some("https://cdr.example.com/ehr/rest/v1/template/tags?templateId=Vital%20Signs")
        );
        for other in [
            ServerType::Ehrbase,
            ServerType::FerroEhr,
            ServerType::Generic,
        ] {
            assert_eq!(tag_filter_url(&tagged_profile(other), &tags), None);
        }
    }

    #[test]
    fn tag_urls_start_at_the_server_root_when_base_url_is_the_api_root() {
        let mut p = tagged_profile(ServerType::BetterPlatform);
        p.base_url = "https://cdr.example.com/ehr/rest/openehr/v1".to_string();
        p.api_path_prefix = Some(String::new());
        assert_eq!(
            template_tags_url(&p, "t").as_deref(),
            Some("https://cdr.example.com/ehr/rest/v1/template/tags?templateId=t")
        );
    }

    #[test]
    fn parses_matching_ids_and_tags() {
        let body = r#"{"templates":[{"templateId":"Vital Signs","tags":{"ward":["icu","er"],"wound":[]}}]}"#;
        let templates = parse_better_templates(200, body).unwrap();
        assert_eq!(template_ids(&templates), ["Vital Signs"]);
        let tags = first_template_tags(&templates);
        assert_eq!(tags["ward"], ["icu", "er"]);
        assert!(tags["wound"].is_empty());
    }

    #[test]
    fn no_content_means_no_templates_but_a_wrong_shape_is_an_error() {
        assert!(parse_better_templates(204, "").unwrap().is_empty());
        assert!(parse_better_templates(200, "[]").is_err());
    }
}

#[cfg(test)]
mod template_example_tests {
    use super::*;

    #[test]
    fn default_request_is_unchanged() {
        assert_eq!(
            standard_example_url("http://h/rest/openehr/v1", "vital signs", "FLAT", None, "medium"),
            "http://h/rest/openehr/v1/definition/template/adl1.4/vital%20signs/example?format=FLAT&detail_level=medium"
        );
    }

    #[test]
    fn type_is_sent_only_when_chosen() {
        let url = standard_example_url("http://h", "t", "JSON", Some("output"), "complete");
        assert!(url.ends_with("?format=JSON&detail_level=complete&type=output"));
    }

    #[test]
    fn better_maps_type_to_example_filter() {
        assert_eq!(
            better_example_url("http://h", "t", "FLAT", None),
            "http://h/rest/v1/template/t/example?format=FLAT&exampleFilter=INPUT"
        );
        assert!(better_example_url("http://h", "t", "FLAT", Some("output"))
            .ends_with("exampleFilter=OUTPUT"));
    }

    #[test]
    fn accept_follows_format_and_server() {
        let ehrbase = ServerType::Ehrbase;
        assert_eq!(example_accept("XML", &ehrbase), "application/xml");
        assert_eq!(
            example_accept("STRUCTURED", &ehrbase),
            "application/openehr.wt.structured+json"
        );
        assert_eq!(example_accept("FLAT", &ehrbase), "application/json");
        assert_eq!(example_accept("JSON", &ehrbase), "application/json");
        // FerroEHR only returns FLAT for the spec's FLAT media type.
        assert_eq!(
            example_accept("FLAT", &ServerType::FerroEhr),
            "application/openehr.wt.flat+json"
        );
        assert_eq!(
            example_accept("JSON", &ServerType::FerroEhr),
            "application/json"
        );
    }
}
