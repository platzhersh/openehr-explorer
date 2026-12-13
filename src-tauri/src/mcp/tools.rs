//! Read-only MCP tools (OEH-189). Each tool calls the same command function
//! the UI uses, so requests go through `send_instrumented` and appear in the
//! Request Inspector. No tool writes to a CDR or returns credentials.

use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig},
    schemars, tool, tool_handler, tool_router, ServerHandler,
};
use serde::{Deserialize, Serialize};

use crate::commands::{composition, ehr, server, template};

/// Longest text a tool returns. Compositions and Web Templates can be several
/// MB; past this the output is cut and says so, to protect the model's context.
const MAX_OUTPUT_CHARS: usize = 60_000;
const DEFAULT_PAGE: usize = 25;
const MAX_PAGE: usize = 100;

#[derive(Clone)]
pub struct OehrMcp {
    app: tauri::AppHandle,
    tool_router: ToolRouter<Self>,
}

impl OehrMcp {
    pub fn new(app: tauri::AppHandle) -> Self {
        Self {
            app,
            tool_router: Self::tool_router(),
        }
    }
}

/// Cut `text` to [`MAX_OUTPUT_CHARS`] on a char boundary and append a marker.
pub(crate) fn truncate_output(text: String) -> String {
    let total = text.chars().count();
    if total <= MAX_OUTPUT_CHARS {
        return text;
    }
    let cut: String = text.chars().take(MAX_OUTPUT_CHARS).collect();
    format!("{cut}\n\n[TRUNCATED: showed {MAX_OUTPUT_CHARS} of {total} characters]")
}

fn ok_json<T: Serialize>(value: &T) -> CallToolResult {
    match serde_json::to_string(value) {
        Ok(s) => CallToolResult::success(vec![ContentBlock::text(truncate_output(s))]),
        Err(e) => fail(format!("Could not serialize result: {e}")),
    }
}

fn fail(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

/// Resolve a profile reference (id, or name, case-insensitive) to its id.
async fn resolve_server(reference: &str) -> Result<String, String> {
    let profiles = server::list_server_profiles().await?;
    let wanted = reference.trim();
    if let Some(p) = profiles.iter().find(|p| p.id == wanted) {
        return Ok(p.id.clone());
    }
    let by_name: Vec<_> = profiles
        .iter()
        .filter(|p| p.name.eq_ignore_ascii_case(wanted))
        .collect();
    match by_name.as_slice() {
        [one] => Ok(one.id.clone()),
        [] => Err(format!(
            "No server profile '{wanted}'. Known profiles: {}. Use list_servers.",
            profiles
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
        _ => Err(format!(
            "Several profiles are named '{wanted}'; use the id from list_servers."
        )),
    }
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ServerArg {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListEhrsArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "Rows to skip (default 0)")]
    pub offset: Option<usize>,
    #[schemars(description = "Page size, 1-100 (default 25)")]
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EhrArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "EHR id (UUID)")]
    pub ehr_id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListCompositionsArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "EHR id (UUID)")]
    pub ehr_id: String,
    #[schemars(description = "Only compositions of this template id")]
    pub template_id: Option<String>,
    #[schemars(description = "Maximum compositions to return, 1-100 (default 25)")]
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetCompositionArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "EHR id (UUID)")]
    pub ehr_id: String,
    #[schemars(description = "Composition uid, e.g. '<uuid>::<system>::1'")]
    pub composition_uid: String,
    #[schemars(description = "'canonical' (default, openEHR JSON) or 'flat' (Web Template FLAT)")]
    pub format: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetWebTemplateArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "Template id, as returned by list_templates")]
    pub template_id: String,
}

#[derive(Serialize)]
struct ServerInfo {
    id: String,
    name: String,
    base_url: String,
    server_type: server::ServerType,
    is_default: bool,
}

#[tool_router]
impl OehrMcp {
    #[tool(
        description = "List the openEHR server profiles configured in openEHR Explorer. Other tools take a profile's name or id as `server`. Credentials are never returned."
    )]
    async fn list_servers(&self) -> CallToolResult {
        match server::list_server_profiles().await {
            Ok(profiles) => ok_json(
                &profiles
                    .into_iter()
                    .map(|p| ServerInfo {
                        id: p.id,
                        name: p.name,
                        base_url: p.base_url,
                        server_type: p.server_type,
                        is_default: p.is_default,
                    })
                    .collect::<Vec<_>>(),
            ),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "List EHRs on a server (ehr_id, creation time, system id), one page at a time. Use `offset` to page; `has_more` says whether another page exists."
    )]
    async fn list_ehrs(&self, Parameters(args): Parameters<ListEhrsArgs>) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        let limit = args.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE);
        match ehr::list_ehrs(
            self.app.clone(),
            id,
            args.offset.unwrap_or(0),
            limit,
            None,
            None,
        )
        .await
        {
            Ok(page) => ok_json(&page),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Get one EHR: id, creation time, subject, queryable/modifiable flags, and a summary list of its compositions."
    )]
    async fn get_ehr(&self, Parameters(args): Parameters<EhrArgs>) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match ehr::get_ehr_detail(self.app.clone(), id, args.ehr_id).await {
            Ok(detail) => ok_json(&detail),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "List the compositions of an EHR (uid, template id, name, composer, commit time), newest first, optionally filtered by template id."
    )]
    async fn list_compositions(
        &self,
        Parameters(args): Parameters<ListCompositionsArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        let limit = args.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE);
        match ehr::get_ehr_detail(self.app.clone(), id, args.ehr_id).await {
            Ok(detail) => {
                let matching: Vec<_> = detail
                    .compositions
                    .into_iter()
                    .filter(|c| {
                        args.template_id
                            .as_deref()
                            .is_none_or(|t| c.template_id.as_deref() == Some(t))
                    })
                    .collect();
                let total = matching.len();
                let shown: Vec<_> = matching.into_iter().take(limit).collect();
                ok_json(&serde_json::json!({
                    "total": total,
                    "returned": shown.len(),
                    "compositions": shown,
                }))
            }
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Get one composition's content, in canonical openEHR JSON (default) or FLAT format. Large compositions are truncated with a marker."
    )]
    async fn get_composition(
        &self,
        Parameters(args): Parameters<GetCompositionArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        let result = match args.format.as_deref().unwrap_or("canonical") {
            "canonical" => {
                composition::get_composition(
                    self.app.clone(),
                    id,
                    args.ehr_id,
                    args.composition_uid,
                )
                .await
            }
            "flat" => {
                composition::get_composition_flat(
                    self.app.clone(),
                    id,
                    args.ehr_id,
                    args.composition_uid,
                )
                .await
            }
            other => {
                return fail(format!(
                    "Unknown format '{other}'; use 'canonical' or 'flat'."
                ))
            }
        };
        match result {
            Ok(value) => ok_json(&value),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "List the templates (operational templates) stored on a server: template id, concept, archetype id, creation time."
    )]
    async fn list_templates(&self, Parameters(args): Parameters<ServerArg>) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match template::list_templates(self.app.clone(), id).await {
            Ok(list) => ok_json(&list),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Get a template's Web Template (JSON tree of its nodes with archetype ids, paths, RM types and constraints). Large templates are truncated with a marker."
    )]
    async fn get_web_template(
        &self,
        Parameters(args): Parameters<GetWebTemplateArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match template::get_web_template(self.app.clone(), id, args.template_id).await {
            Ok(value) => ok_json(&value),
            Err(e) => fail(e),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for OehrMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "Read-only access to the openEHR CDRs configured in openEHR Explorer. \
             Start with list_servers, then pass a profile name as `server`. \
             Tool results can contain patient data.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_output_is_unchanged() {
        assert_eq!(truncate_output("abc".into()), "abc");
    }

    #[test]
    fn long_output_is_cut_and_marked() {
        let out = truncate_output("é".repeat(MAX_OUTPUT_CHARS + 10));
        assert!(out.contains("[TRUNCATED: showed 60000 of 60010 characters]"));
        assert!(out.starts_with("éé"));
    }
}
