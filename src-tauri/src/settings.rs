use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::commands::server::ServerProfile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalSettings {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub terminology_server_url: Option<String>,
    #[serde(default = "default_check_updates_on_startup")]
    pub check_updates_on_startup: bool,
    /// Opt-in flag for anonymous usage analytics (Aptabase). Defaults to `false`
    /// per ADR-0018 — no events are sent unless the user explicitly enables it
    /// from the Settings page.
    #[serde(default)]
    pub analytics_enabled: bool,
    /// Tracks whether we've already prompted the user for an analytics
    /// consent decision. Defaults to `false`, which means "never asked" —
    /// the frontend shows a one-time first-run dialog when it sees this
    /// flag, then flips it to `true` regardless of which choice the user
    /// made. This is how we distinguish "user explicitly opted out" from
    /// "we haven't asked yet" without having to make `analytics_enabled`
    /// an `Option<bool>`.
    #[serde(default)]
    pub analytics_consent_asked: bool,
    /// Master toggle for the route-aware feature tour and "What's New"
    /// system (see PRD-0018). When `false`, tours never auto-start and the
    /// What's New modal never appears on version upgrades — the user can
    /// still trigger either manually. Defaults to `true`.
    #[serde(default = "default_tours_enabled")]
    pub tours_enabled: bool,
    /// Whether the one-time "Show product tours?" question has been answered.
    /// Until it is, no tour auto-starts; the frontend asks first and stores the
    /// answer in `tours_enabled`.
    #[serde(default)]
    pub tours_preference_asked: bool,
    /// IDs of feature tours the user has completed or explicitly skipped.
    /// A tour whose ID appears here never auto-starts again, though it can
    /// still be replayed manually from Settings.
    #[serde(default)]
    pub completed_tours: Vec<String>,
    /// App version the user last saw the "What's New" summary for. `None`
    /// means either a fresh install or an upgrade from a version predating
    /// this field — both are treated as "nothing to announce yet" so we
    /// don't dump the full changelog on a brand-new user; the frontend just
    /// records the current version as the baseline.
    #[serde(default)]
    pub last_seen_version: Option<String>,
    /// App version of the previous launch, updated on every launch (unlike
    /// `last_seen_version`, which only moves when What's New is acknowledged).
    /// Lets the frontend detect "first launch after an upgrade" for the
    /// `app_updated` analytics event even when tours / What's New are off.
    #[serde(default)]
    pub last_launched_version: Option<String>,
    /// Send `User-Agent: openehr-explorer/<version>` on requests to CDRs so
    /// servers and proxies can identify the app. Defaults to `true`; users can
    /// turn it off in Settings.
    #[serde(default = "default_send_user_agent")]
    pub send_user_agent: bool,
    /// Start "Copy as code" snippets with a comment naming openEHR Explorer
    /// (OEH-177). Defaults to `true`.
    #[serde(default = "default_snippet_attribution")]
    pub snippet_attribution: bool,
    /// Whether the one-time "How did you hear about openEHR Explorer?" question
    /// (OEH-178) has been shown. Only ever asked after analytics consent.
    #[serde(default)]
    pub heard_about_us_asked: bool,
    /// Run the optional local MCP server (OEH-189). Off by default; it exposes
    /// read-only access to the configured CDRs to MCP clients on this machine.
    #[serde(default)]
    pub mcp_enabled: bool,
    /// TCP port of the MCP server, bound to 127.0.0.1 only.
    #[serde(default = "default_mcp_port")]
    pub mcp_port: u16,
}

pub const DEFAULT_MCP_PORT: u16 = 7399;

fn default_mcp_port() -> u16 {
    DEFAULT_MCP_PORT
}

fn default_snippet_attribution() -> bool {
    true
}

fn default_send_user_agent() -> bool {
    true
}

/// Mirror of `GlobalSettings::send_user_agent`, readable from the synchronous
/// request builder without re-reading `settings.json` on every request.
static SEND_USER_AGENT: AtomicBool = AtomicBool::new(true);

pub fn send_user_agent_enabled() -> bool {
    SEND_USER_AGENT.load(Ordering::Relaxed)
}

fn default_tours_enabled() -> bool {
    true
}

fn default_version() -> u32 {
    1
}

fn default_check_updates_on_startup() -> bool {
    true
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            version: 1,
            terminology_server_url: Some("https://tx.fhir.ch/r4".to_string()),
            check_updates_on_startup: true,
            analytics_enabled: false,
            analytics_consent_asked: false,
            tours_enabled: true,
            tours_preference_asked: false,
            completed_tours: Vec::new(),
            last_seen_version: None,
            last_launched_version: None,
            send_user_agent: true,
            snippet_attribution: true,
            heard_about_us_asked: false,
            mcp_enabled: false,
            mcp_port: DEFAULT_MCP_PORT,
        }
    }
}

fn get_settings_path() -> PathBuf {
    let config_dir = crate::paths::config_dir();
    fs::create_dir_all(&config_dir).ok();
    config_dir.join("settings.json")
}

pub fn load_settings() -> GlobalSettings {
    let path = get_settings_path();
    if path.exists() {
        let data = fs::read_to_string(&path).unwrap_or_default();
        let settings = serde_json::from_str::<GlobalSettings>(&data).unwrap_or_default();
        SEND_USER_AGENT.store(settings.send_user_agent, Ordering::Relaxed);
        settings
    } else {
        let settings = GlobalSettings::default();
        // Write defaults on first launch
        if let Ok(data) = serde_json::to_string_pretty(&settings) {
            fs::write(&path, data).ok();
        }
        settings
    }
}

fn save_settings_to_disk(settings: &GlobalSettings) -> Result<(), String> {
    let path = get_settings_path();
    let data = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    // Same message shape as profile saves, so the UI can recognise a write failure.
    fs::write(&path, data).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Resolve the effective terminology server URL using the two-level hierarchy:
/// profile override > global default > None
pub fn effective_terminology_url(
    profile: &ServerProfile,
    settings: &GlobalSettings,
) -> Option<String> {
    profile
        .terminology_url
        .clone()
        .or_else(|| settings.terminology_server_url.clone())
}

#[tauri::command]
pub async fn get_config_dir() -> Result<String, String> {
    let config_dir = crate::paths::config_dir();
    config_dir
        .to_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "Could not determine config directory".to_string())
}

#[tauri::command]
pub async fn get_settings() -> Result<GlobalSettings, String> {
    Ok(load_settings())
}

/// Persist settings to `settings.json`, then update panic-reporting consent and
/// return the saved settings.
///
/// # Errors
/// Returns serialization or file-write errors as strings. On failure, the
/// panic-reporting consent mirror is left unchanged.
#[tauri::command]
pub async fn save_settings(
    app: tauri::AppHandle,
    settings: GlobalSettings,
) -> Result<GlobalSettings, String> {
    if settings.mcp_enabled && settings.mcp_port < crate::mcp::MIN_MCP_PORT {
        return Err(format!(
            "The MCP server port must be between {} and 65535.",
            crate::mcp::MIN_MCP_PORT
        ));
    }
    save_settings_to_disk(&settings)?;
    SEND_USER_AGENT.store(settings.send_user_agent, Ordering::Relaxed);
    crate::crash_report::set_enabled(settings.analytics_enabled);
    // Start/stop/rebind the MCP server. A failure (e.g. port in use) is kept
    // in the server state and surfaced by `get_mcp_status`, not as a save error.
    crate::mcp::apply(&app, settings.mcp_enabled, settings.mcp_port).await;
    Ok(settings)
}
