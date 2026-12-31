//! Optional local MCP server (OEH-189, ADR-0042).
//!
//! Exposes **read-only** access to the configured CDRs to MCP clients running
//! on this machine (Claude Code, Claude Desktop, Cursor, …). It is off unless
//! the user enables it in Settings.
//!
//! Security model:
//! - binds to `127.0.0.1` only (hardcoded, not configurable);
//! - every request needs `Authorization: Bearer <token>`; the token is random
//!   and lives in the credential store, never in `settings.json`;
//! - `Host` and `Origin` are validated by the rmcp transport (DNS-rebinding
//!   and browser cross-origin protection);
//! - tools never return credentials and never write to a CDR.

mod aql;
mod resources;
mod tools;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, RwLock};

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use serde::Serialize;
use tauri::Manager;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::commands::server::{credential_manager, get_config_dir};

/// Credential-store slot for the access token: `<profile_id>:<field>`.
const TOKEN_OWNER: &str = "mcp-server";
const TOKEN_FIELD: &str = "access_token";
/// Path the MCP endpoint is served on.
pub const MCP_PATH: &str = "/mcp";

struct Running {
    port: u16,
    cancel: CancellationToken,
    task: tokio::task::JoinHandle<()>,
}

/// Tauri-managed state of the MCP server.
#[derive(Default)]
pub struct McpState {
    running: Mutex<Option<Running>>,
    last_error: Mutex<Option<String>>,
    /// Current token, shared with the auth middleware so a regenerated token
    /// takes effect immediately.
    token: Arc<RwLock<String>>,
    /// Serialises `apply` so rapid settings saves cannot race on the port.
    lifecycle: tokio::sync::Mutex<()>,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpStatus {
    pub running: bool,
    pub port: Option<u16>,
    /// Why the server is not running although it is enabled (e.g. port in use).
    pub error: Option<String>,
    pub url: Option<String>,
}

fn generate_token() -> String {
    // Two v4 UUIDs: 244 random bits from the OS CSPRNG.
    format!(
        "oehr_{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

fn load_or_create_token() -> Result<String, String> {
    let mgr = credential_manager();
    let dir = get_config_dir();
    // A failed load (e.g. no keychain on a fresh install) counts as "no token
    // yet": storing then falls back to the encrypted file, and a store that
    // really cannot work reports its own error.
    if let Ok(Some(existing)) = mgr.load_secret(TOKEN_OWNER, TOKEN_FIELD, &dir) {
        if !existing.is_empty() {
            return Ok(existing);
        }
    }
    let token = generate_token();
    mgr.store_secret(TOKEN_OWNER, TOKEN_FIELD, token.clone(), &dir)?;
    Ok(token)
}

/// Constant-time comparison, so response timing does not leak the token.
fn tokens_equal(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn require_token(
    State(token): State<Arc<RwLock<String>>>,
    req: Request,
    next: Next,
) -> Response {
    let presented = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let expected = token.read().map(|t| t.clone()).unwrap_or_default();
    match presented {
        Some(p) if !expected.is_empty() && tokens_equal(p.as_bytes(), expected.as_bytes()) => {
            next.run(req).await
        }
        _ => (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
            "Missing or invalid access token",
        )
            .into_response(),
    }
}

/// The HTTP surface: the MCP endpoint behind the token check, with `Host` and
/// `Origin` validation inside the rmcp transport.
fn build_router<H, F>(
    factory: F,
    token: Arc<RwLock<String>>,
    cancel: &CancellationToken,
) -> axum::Router
where
    H: rmcp::ServerHandler,
    F: Fn() -> H + Send + Sync + 'static,
{
    let config = StreamableHttpServerConfig::default()
        .with_allowed_hosts(["localhost", "127.0.0.1", "::1"])
        // Browsers always send `Origin`; MCP clients do not. Reject every
        // request that carries one so a web page cannot talk to this server.
        .enforce_origin_validation()
        .with_cancellation_token(cancel.child_token());

    let service: StreamableHttpService<H, LocalSessionManager> =
        StreamableHttpService::new(move || Ok(factory()), Default::default(), config);

    axum::Router::new()
        .route_service(MCP_PATH, service)
        .layer(middleware::from_fn_with_state(token, require_token))
}

/// Stop the server and wait until its listener is released, so the port can
/// be bound again at once. Open connections can delay a graceful shutdown, so
/// the wait is bounded; after that the task is aborted, which drops the socket.
async fn stop(state: &McpState) {
    let running = state.running.lock().unwrap().take();
    if let Some(mut running) = running {
        running.cancel.cancel();
        let wait = std::time::Duration::from_secs(2);
        if tokio::time::timeout(wait, &mut running.task).await.is_err() {
            running.task.abort();
            let _ = running.task.await;
        }
    }
}

async fn start(app: &tauri::AppHandle, port: u16) -> Result<(), String> {
    let state = app.state::<McpState>();

    let token = load_or_create_token()?;
    *state.token.write().map_err(|e| e.to_string())? = token;

    // Bind first so a busy port is reported to the caller, not lost in a task.
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("Could not listen on 127.0.0.1:{port}: {e}"))?;

    let cancel = CancellationToken::new();
    let handle = app.clone();
    let router = build_router(
        move || tools::OehrMcp::new(handle.clone()),
        state.token.clone(),
        &cancel,
    );

    let shutdown = cancel.clone();
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async move { shutdown.cancelled_owned().await })
            .await;
    });

    *state.running.lock().unwrap() = Some(Running { port, cancel, task });
    Ok(())
}

/// Lowest port the server accepts (the privileged range is refused).
pub const MIN_MCP_PORT: u16 = 1024;

/// Bring the server in line with the settings: start, stop or rebind.
/// Errors are recorded for [`get_mcp_status`]; they are not returned.
pub async fn apply(app: &tauri::AppHandle, enabled: bool, port: u16) {
    let state = app.state::<McpState>();
    let _guard = state.lifecycle.lock().await;

    let running_port = state.running.lock().unwrap().as_ref().map(|r| r.port);
    if enabled && running_port == Some(port) {
        return;
    }
    stop(&state).await;
    *state.last_error.lock().unwrap() = None;
    if !enabled {
        return;
    }
    if port < MIN_MCP_PORT {
        let e = format!("The MCP server port must be between {MIN_MCP_PORT} and 65535.");
        eprintln!("MCP server not started: {e}");
        *state.last_error.lock().unwrap() = Some(e);
        return;
    }
    if let Err(e) = start(app, port).await {
        eprintln!("MCP server not started: {e}");
        *state.last_error.lock().unwrap() = Some(e);
    }
}

#[tauri::command]
pub fn get_mcp_status(state: tauri::State<'_, McpState>) -> McpStatus {
    let port = state.running.lock().unwrap().as_ref().map(|r| r.port);
    McpStatus {
        running: port.is_some(),
        port,
        error: state.last_error.lock().unwrap().clone(),
        url: port.map(|p| format!("http://127.0.0.1:{p}{MCP_PATH}")),
    }
}

/// The access token, for the Settings page's copy button and config snippets.
#[tauri::command]
pub async fn get_mcp_token() -> Result<String, String> {
    load_or_create_token()
}

/// Replace the access token. Clients using the old one are rejected at once.
#[tauri::command]
pub async fn regenerate_mcp_token(state: tauri::State<'_, McpState>) -> Result<String, String> {
    // Rotation and rebind must not interleave: a rebind that loaded the old
    // token earlier could otherwise publish it after the rotation.
    let _guard = state.lifecycle.lock().await;
    let token = generate_token();
    credential_manager().store_secret(
        TOKEN_OWNER,
        TOKEN_FIELD,
        token.clone(),
        &get_config_dir(),
    )?;
    *state.token.write().map_err(|e| e.to_string())? = token.clone();
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rmcp::model::{ServerCapabilities, ServerConfig};

    #[derive(Clone)]
    struct Dummy;
    impl rmcp::ServerHandler for Dummy {
        fn get_info(&self) -> ServerConfig {
            ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
        }
    }

    const INIT: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#;

    /// Serve the real router on an ephemeral port; returns its URL.
    async fn serve() -> (String, CancellationToken) {
        let cancel = CancellationToken::new();
        let token = Arc::new(RwLock::new("secret-token".to_string()));
        let router = build_router(|| Dummy, token, &cancel);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = cancel.clone();
        tokio::spawn(async move {
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(async move { shutdown.cancelled_owned().await })
                .await;
        });
        (format!("http://{addr}{MCP_PATH}"), cancel)
    }

    fn post(url: &str) -> reqwest::RequestBuilder {
        reqwest::Client::new()
            .post(url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .body(INIT)
    }

    #[tokio::test]
    async fn rejects_missing_or_wrong_token() {
        let (url, cancel) = serve().await;
        assert_eq!(post(&url).send().await.unwrap().status(), 401);
        let wrong = post(&url).header("Authorization", "Bearer nope");
        assert_eq!(wrong.send().await.unwrap().status(), 401);
        let basic = post(&url).header("Authorization", "Basic secret-token");
        assert_eq!(basic.send().await.unwrap().status(), 401);
        cancel.cancel();
    }

    #[tokio::test]
    async fn accepts_the_right_token() {
        let (url, cancel) = serve().await;
        let resp = post(&url)
            .header("Authorization", "Bearer secret-token")
            .send()
            .await
            .unwrap();
        assert!(resp.status().is_success(), "status {}", resp.status());
        cancel.cancel();
    }

    #[tokio::test]
    async fn rejects_browser_origin_and_foreign_host_even_with_token() {
        let (url, cancel) = serve().await;
        let origin = post(&url)
            .header("Authorization", "Bearer secret-token")
            .header("Origin", "https://evil.example");
        assert_eq!(origin.send().await.unwrap().status(), 403);
        let host = post(&url)
            .header("Authorization", "Bearer secret-token")
            .header("Host", "evil.example");
        assert_eq!(host.send().await.unwrap().status(), 403);
        cancel.cancel();
    }

    #[test]
    fn tokens_are_long_and_distinct() {
        let (a, b) = (generate_token(), generate_token());
        assert!(a.starts_with("oehr_") && a.len() >= 64);
        assert_ne!(a, b);
    }

    #[test]
    fn token_comparison() {
        assert!(tokens_equal(b"abc", b"abc"));
        assert!(!tokens_equal(b"abc", b"abd"));
        assert!(!tokens_equal(b"abc", b"abcd"));
        assert!(!tokens_equal(b"", b"x"));
    }
}
