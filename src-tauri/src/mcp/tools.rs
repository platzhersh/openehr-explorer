//! Read-only MCP tools (OEH-189). Each tool calls the same command function
//! the UI uses, so requests go through `send_instrumented` and appear in the
//! Request Inspector. No tool writes to a CDR or returns credentials.

use rmcp::{
    handler::server::{
        router::{prompt::PromptRouter, tool::ToolRouter},
        wrapper::Parameters,
    },
    model::{
        CallToolResult, ContentBlock, ErrorData, ListResourceTemplatesResult, ListResourcesResult,
        PaginatedRequestParams, PromptMessage, ReadResourceRequestParams, ReadResourceResponse,
        ReadResourceResult, Resource, ResourceContents, ResourceTemplate, Role, ServerCapabilities,
        ServerConfig,
    },
    prompt, prompt_handler, prompt_router, schemars,
    service::RequestContext,
    tool, tool_handler, tool_router, RoleServer, ServerHandler,
};
use serde::{Deserialize, Serialize};

use super::{aql, resources};
use crate::commands::{composition, contribution, ehr, query, server, template, terminology};

/// Longest text a tool returns. Compositions and Web Templates can be several
/// MB; past this the output is cut and says so, to protect the model's context.
const MAX_OUTPUT_CHARS: usize = 60_000;
const DEFAULT_PAGE: usize = 25;
const MAX_PAGE: usize = 100;
const DEFAULT_AQL_ROWS: usize = 100;
const MAX_AQL_ROWS: usize = 500;
const DEFAULT_PATHS: usize = 100;
const MAX_PATHS: usize = 300;
const CHEATSHEET_URI: &str = "aql://cheatsheet";

#[derive(Clone)]
pub struct OehrMcp {
    app: tauri::AppHandle,
    tool_router: ToolRouter<Self>,
    prompt_router: PromptRouter<Self>,
}

impl OehrMcp {
    pub fn new(app: tauri::AppHandle) -> Self {
        Self {
            app,
            tool_router: Self::tool_router(),
            prompt_router: Self::prompt_router(),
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

/// A tool error whose text is the JSON of `value` (so the model can read it).
fn ok_json_error<T: Serialize>(value: &T) -> CallToolResult {
    match serde_json::to_string(value) {
        Ok(s) => fail(s),
        Err(e) => fail(format!("Could not serialize result: {e}")),
    }
}

/// Error text is bounded like successful output: a CDR can return a huge error body.
fn fail(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(truncate_output(message.into()))])
}

/// Escape `value` for use inside a single-quoted AQL string literal.
fn aql_string_inner(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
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

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AqlArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "The AQL query (SELECT only). Include a LIMIT.")]
    pub query: String,
    #[schemars(description = "Most rows to return, 1-500 (default 100)")]
    pub max_rows: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ValidateAqlArgs {
    #[schemars(description = "The AQL query to check")]
    pub query: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AqlPathsArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "Template id, as returned by list_templates")]
    pub template_id: String,
    #[schemars(
        description = "Only entries whose name, path or archetype id contains this text (case-insensitive)"
    )]
    pub search: Option<String>,
    #[schemars(description = "Most entries to return, 1-300 (default 100)")]
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WriteAqlArgs {
    #[schemars(description = "What the query should find, in plain words")]
    pub goal: String,
    #[schemars(description = "Server profile name or id, if known")]
    pub server: Option<String>,
    #[schemars(description = "Template id, if known")]
    pub template_id: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CodeArgs {
    #[schemars(description = "Server profile name or id (its terminology server is used)")]
    pub server: String,
    #[schemars(
        description = "Code system: an openEHR terminology id such as 'SNOMED-CT', 'LOINC' or 'ICD10', or a FHIR system URL"
    )]
    pub system: String,
    #[schemars(description = "The code")]
    pub code: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ValidateCodeArgs {
    #[schemars(description = "Server profile name or id (its terminology server is used)")]
    pub server: String,
    #[schemars(description = "Code system, as for terminology_lookup")]
    pub system: String,
    #[schemars(description = "The code to check")]
    pub code: String,
    #[schemars(
        description = "Value set URL: check membership in it, not just that the code exists"
    )]
    pub value_set: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExpandArgs {
    #[schemars(description = "Server profile name or id (its terminology server is used)")]
    pub server: String,
    #[schemars(description = "Value set URL")]
    pub value_set: String,
    #[schemars(description = "Text filter on display, e.g. 'diabetes'")]
    pub filter: Option<String>,
    #[schemars(description = "Most codes to return, 1-100 (default 20)")]
    pub count: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SubsumesArgs {
    #[schemars(description = "Server profile name or id (its terminology server is used)")]
    pub server: String,
    #[schemars(description = "Code system, as for terminology_lookup")]
    pub system: String,
    #[schemars(description = "First code")]
    pub code_a: String,
    #[schemars(description = "Second code")]
    pub code_b: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CompositionVersionsArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "EHR id (UUID)")]
    pub ehr_id: String,
    #[schemars(
        description = "Versioned object uid: the composition uid without its '::system::version' suffix"
    )]
    pub versioned_object_uid: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct VersionContributionArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "EHR id (UUID)")]
    pub ehr_id: String,
    #[schemars(description = "Versioned object uid of the composition")]
    pub versioned_object_uid: String,
    #[schemars(description = "Full version uid, e.g. '<uuid>::<system>::2'")]
    pub version_uid: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ContributionArgs {
    #[schemars(description = "Server profile name or id, as returned by list_servers")]
    pub server: String,
    #[schemars(description = "EHR id (UUID)")]
    pub ehr_id: String,
    #[schemars(description = "Contribution uid, e.g. from get_composition_version_contribution")]
    pub contribution_uid: String,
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

    #[tool(
        description = "Run a read-only AQL SELECT query on a server and return columns and rows (capped at max_rows). Rejects anything that is not a SELECT. Use get_aql_paths for exact paths and validate_aql first; always include a LIMIT. Results can contain patient data."
    )]
    async fn execute_aql(&self, Parameters(args): Parameters<AqlArgs>) -> CallToolResult {
        let lint = aql::lint_aql(&args.query);
        if !lint.valid {
            return ok_json_error(&lint);
        }
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        let cap = args
            .max_rows
            .unwrap_or(DEFAULT_AQL_ROWS)
            .clamp(1, MAX_AQL_ROWS);
        let (sent_query, limit_added) = aql::bounded_query(&args.query, cap);
        match query::execute_aql(self.app.clone(), id, sent_query).await {
            Ok(result) => {
                let returned = result.rows.len();
                let shown: Vec<_> = result.rows.into_iter().take(cap).collect();
                let mut out = serde_json::json!({
                    "columns": result.columns,
                    "rows": shown,
                    "rows_returned_by_server": returned,
                    "rows_shown": shown.len(),
                    "rows_cut": returned > shown.len(),
                    "execution_time_ms": result.execution_time_ms,
                    "warnings": lint.warnings,
                });
                if limit_added {
                    out["limit_added"] = format!(
                        "The query had no LIMIT, so LIMIT {} was appended to bound the result.",
                        cap + 1
                    )
                    .into();
                }
                if returned == 0 {
                    out["note"] = "Empty result. It can mean no matching data, a wrong template id or path, or a CDR limit (see aql://cheatsheet).".into();
                }
                ok_json(&out)
            }
            Err(e) => match aql::error_hint(&e) {
                Some(hint) => fail(format!("{e}\n\nHint: {hint}")),
                None => fail(e),
            },
        }
    }

    #[tool(
        description = "Check an AQL query without running it: it must be a single SELECT with a FROM clause, balanced brackets and quotes. Also warns about a missing LIMIT and about patterns known to fail on EHRBase. A passing check does not guarantee the CDR accepts the query."
    )]
    fn validate_aql(&self, Parameters(args): Parameters<ValidateAqlArgs>) -> CallToolResult {
        ok_json(&aql::lint_aql(&args.query))
    }

    #[tool(
        description = "List the AQL paths of a template, from its Web Template: archetypes you can bind with CONTAINS, and value elements you can SELECT (with the attributes to append, such as magnitude and units). Use `search` to narrow it. Paths start at the composition: write `c` before them for `COMPOSITION c`, or use path_in_archetype with the alias of the archetype."
    )]
    async fn get_aql_paths(&self, Parameters(args): Parameters<AqlPathsArgs>) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        let web_template = match template::get_web_template(
            self.app.clone(),
            id,
            args.template_id.clone(),
        )
        .await
        {
            Ok(v) => v,
            Err(e) => return fail(e),
        };
        let paths = aql::extract_aql_paths(&web_template);
        let needle = args.search.as_deref().map(str::to_lowercase);
        let matching: Vec<_> = paths
            .entries
            .into_iter()
            .filter(|e| match &needle {
                None => true,
                Some(n) => {
                    e.name.to_lowercase().contains(n)
                        || e.aql_path.to_lowercase().contains(n)
                        || e.archetype_id
                            .as_deref()
                            .is_some_and(|a| a.to_lowercase().contains(n))
                }
            })
            .collect();
        let total = matching.len();
        let limit = args.limit.unwrap_or(DEFAULT_PATHS).clamp(1, MAX_PATHS);
        let shown: Vec<_> = matching.into_iter().take(limit).collect();
        let from_example = match &paths.composition_archetype_id {
            Some(a) => format!(
                "FROM EHR e CONTAINS COMPOSITION c [{a}] WHERE c/archetype_details/template_id/value = '{}'",
                aql_string_inner(&args.template_id)
            ),
            None => format!(
                "FROM EHR e CONTAINS COMPOSITION c WHERE c/archetype_details/template_id/value = '{}'",
                aql_string_inner(&args.template_id)
            ),
        };
        ok_json(&serde_json::json!({
            "template_id": args.template_id,
            "from_example": from_example,
            "total_matches": total,
            "shown": shown.len(),
            "entries": shown,
        }))
    }

    #[tool(
        description = "Describe a code from a terminology server (display, definition, properties, designations). Uses the terminology server set on the profile, else the global one in Settings. The code and system are sent to that server."
    )]
    async fn terminology_lookup(&self, Parameters(args): Parameters<CodeArgs>) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match terminology::describe_code(self.app.clone(), id, args.system, args.code).await {
            Ok(d) => ok_json(&d),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Check that a code exists in a code system, and optionally that it belongs to a value set."
    )]
    async fn terminology_validate(
        &self,
        Parameters(args): Parameters<ValidateCodeArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match terminology::validate_code(
            self.app.clone(),
            id,
            args.system,
            args.code,
            args.value_set,
        )
        .await
        {
            Ok(v) => ok_json(&v),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "List the codes of a value set, optionally filtered by text. Use it to find a code for a display term."
    )]
    async fn terminology_expand_valueset(
        &self,
        Parameters(args): Parameters<ExpandArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        let count = args.count.unwrap_or(20).clamp(1, 100);
        match terminology::expand_valueset(
            self.app.clone(),
            id,
            args.value_set,
            args.filter,
            Some(count),
        )
        .await
        {
            Ok(v) => ok_json(&v),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Test whether one code subsumes the other in a code system (is-a hierarchy), e.g. whether a SNOMED CT concept is a kind of another."
    )]
    async fn terminology_subsumes(
        &self,
        Parameters(args): Parameters<SubsumesArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match terminology::test_subsumption(
            self.app.clone(),
            id,
            args.system,
            args.code_a,
            args.code_b,
        )
        .await
        {
            Ok(v) => ok_json(&v),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "List the versions of a composition (version id, preceding version, lifecycle state, commit audit: who, when, change type)."
    )]
    async fn get_composition_versions(
        &self,
        Parameters(args): Parameters<CompositionVersionsArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match composition::get_composition_versions(
            self.app.clone(),
            id,
            args.ehr_id,
            args.versioned_object_uid,
        )
        .await
        {
            Ok(v) => ok_json(&v),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "List the revision history of an EHR's EHR_STATUS (who changed the subject, queryable or modifiable flags, and when)."
    )]
    async fn get_ehr_status_versions(
        &self,
        Parameters(args): Parameters<EhrArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match ehr::get_ehr_status_versions(self.app.clone(), id, args.ehr_id).await {
            Ok(v) => ok_json(&v),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Find the contribution (commit) a composition version belongs to. Returns its uid, or null if the server does not link it. Pass the uid to get_contribution."
    )]
    async fn get_composition_version_contribution(
        &self,
        Parameters(args): Parameters<VersionContributionArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match composition::get_composition_version_contribution(
            self.app.clone(),
            id,
            args.ehr_id,
            args.versioned_object_uid,
            args.version_uid,
        )
        .await
        {
            Ok(uid) => ok_json(&serde_json::json!({ "contribution_uid": uid })),
            Err(e) => fail(e),
        }
    }

    #[tool(
        description = "Get a contribution: the audit record of one commit (who, when, change type, description) and the versions it contains."
    )]
    async fn get_contribution(
        &self,
        Parameters(args): Parameters<ContributionArgs>,
    ) -> CallToolResult {
        let id = match resolve_server(&args.server).await {
            Ok(id) => id,
            Err(e) => return fail(e),
        };
        match contribution::get_contribution(
            self.app.clone(),
            id,
            args.ehr_id,
            args.contribution_uid,
        )
        .await
        {
            Ok(v) => ok_json(&v),
            Err(e) => fail(e),
        }
    }
}

#[prompt_router]
impl OehrMcp {
    #[prompt(
        name = "write_aql",
        description = "Help write and run an AQL query against an openEHR server for a stated goal."
    )]
    async fn write_aql(&self, Parameters(args): Parameters<WriteAqlArgs>) -> Vec<PromptMessage> {
        let mut ask = format!("Write an AQL query for this goal: {}\n", args.goal);
        if let Some(s) = &args.server {
            ask.push_str(&format!("Server: {s}\n"));
        }
        if let Some(t) = &args.template_id {
            ask.push_str(&format!("Template: {t}\n"));
        }
        vec![
            PromptMessage::new_text(Role::User, ask),
            PromptMessage::new_text(
                Role::Assistant,
                "I will work in this order: read the aql://cheatsheet resource; \
                 list_servers and list_templates to find the server and template; \
                 get_aql_paths with a search term for exact paths (I will not guess at-codes); \
                 write the query with a LIMIT; validate_aql; then execute_aql. \
                 If the result is empty I will check the template id, the paths and the known CDR limits \
                 before concluding there is no data.",
            ),
        ]
    }
}

#[tool_handler(router = self.tool_router)]
#[prompt_handler(router = self.prompt_router)]
impl ServerHandler for OehrMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .enable_resources()
                .build(),
        )
        .with_instructions(
            "Read-only access to the openEHR CDRs configured in openEHR Explorer. \
             Start with list_servers, then pass a profile name as `server`. \
             For AQL, read the aql://cheatsheet resource or use the write_aql prompt, \
             then get_aql_paths, validate_aql and execute_aql. \
             terminology_* tools query the profile's terminology server (codes are sent there); \
             get_*_versions and get_contribution show version history. \
             Templates and compositions are also readable as openehr:// resources. \
             Tool results can contain patient data.",
        )
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(vec![Resource::new(
            CHEATSHEET_URI,
            "aql-cheatsheet",
        )
        .with_title("AQL cheat sheet")
        .with_description(
            "AQL syntax, value attributes by data type, known CDR limits, and a working method.",
        )
        .with_mime_type("text/markdown")]))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        Ok(ListResourceTemplatesResult::with_all_items(vec![
            ResourceTemplate::new(resources::TEMPLATE_URI_TEMPLATE, "web-template")
                .with_title("Web Template")
                .with_description(
                    "A template's Web Template (JSON). `server` is a profile name or id.",
                )
                .with_mime_type("application/json"),
            ResourceTemplate::new(resources::COMPOSITION_URI_TEMPLATE, "composition")
                .with_title("Composition")
                .with_description("A composition in canonical JSON. Contains patient data.")
                .with_mime_type("application/json"),
        ]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if request.uri == CHEATSHEET_URI {
            return Ok(ReadResourceResult::new(vec![ResourceContents::text(
                aql::CHEATSHEET,
                request.uri,
            )
            .with_mime_type("text/markdown")])
            .into());
        }
        let reference = resources::parse(&request.uri).ok_or_else(|| {
            ErrorData::resource_not_found(format!("no resource at {}", request.uri), None)
        })?;
        let internal = |e: String| ErrorData::internal_error(e, None);
        let value = match reference {
            resources::ResourceRef::Template {
                server,
                template_id,
            } => {
                let id = resolve_server(&server).await.map_err(internal)?;
                template::get_web_template(self.app.clone(), id, template_id)
                    .await
                    .map_err(internal)?
            }
            resources::ResourceRef::Composition {
                server,
                ehr_id,
                composition_uid,
            } => {
                let id = resolve_server(&server).await.map_err(internal)?;
                composition::get_composition(self.app.clone(), id, ehr_id, composition_uid)
                    .await
                    .map_err(internal)?
            }
        };
        let text = serde_json::to_string(&value).map_err(|e| internal(e.to_string()))?;
        // A resource is declared as JSON, so never hand out a cut-off document.
        let size = text.chars().count();
        if size > MAX_OUTPUT_CHARS {
            return Err(ErrorData::invalid_params(
                format!(
                    "resource is too large to return as JSON ({size} characters, limit {MAX_OUTPUT_CHARS}); \
                     use the matching tool, or an AQL query that selects only the paths you need"
                ),
                None,
            ));
        }
        Ok(ReadResourceResult::new(vec![
            ResourceContents::text(text, request.uri).with_mime_type("application/json")
        ])
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aql_literals_keep_apostrophes_and_backslashes() {
        assert_eq!(aql_string_inner("O'Brien\\x"), "O\\'Brien\\\\x");
        assert_eq!(aql_string_inner("plain.v1"), "plain.v1");
    }

    #[test]
    fn tool_errors_are_bounded() {
        let r = fail("x".repeat(MAX_OUTPUT_CHARS + 5));
        let text = serde_json::to_string(&r).unwrap();
        assert!(text.contains("TRUNCATED"));
    }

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
