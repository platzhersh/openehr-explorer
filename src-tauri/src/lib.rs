mod commands;
pub mod crash_report;
pub mod credentials;
pub mod inspector;
pub mod mcp;
pub mod paths;
pub mod settings;

use commands::{
    composition, contribution, dashboard, ehr, query, server, template, terminology, tx_registry,
};
#[cfg(not(target_os = "macos"))]
use tauri::menu::HELP_SUBMENU_ID;
use tauri::Manager;
use tauri::{
    image::Image,
    menu::{AboutMetadata, AboutMetadataBuilder, Menu, MenuItem, MenuItemKind, PredefinedMenuItem},
    Emitter,
};
use tauri_plugin_aptabase::EventTracker;
#[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
use tauri_plugin_deep_link::DeepLinkExt;

/// Display name shown in the native "About" dialog/panel, matching
/// `productName` in `tauri.conf.json`.
const APP_NAME: &str = "openEHR Explorer";

/// Menu id for the manually-triggered "Check for Updates…" item added to the
/// native app menu (see `install_update_check_menu_item`). The frontend
/// listens for the `check-for-updates-requested` event emitted when this
/// item is clicked and runs the same update check as the Settings page
/// button / startup check.
const CHECK_FOR_UPDATES_MENU_ID: &str = "check_for_updates";

/// Builds the metadata shown in the native "About" dialog/panel.
///
/// `Menu::default` wires up a "Check for Updates…" item and a predefined
/// About item, but that default About item has no icon of its own — the OS
/// falls back to a generic placeholder (e.g. a blank folder on macOS for a
/// dev build that isn't a signed `.app` bundle). Setting `icon` explicitly
/// here makes the app's own logo show up in the About dialog on every
/// platform, dev and release builds alike.
fn about_metadata() -> AboutMetadata<'static> {
    let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))
        .expect("bundled icons/icon.png must be a valid PNG");

    AboutMetadataBuilder::new()
        .name(Some(APP_NAME))
        .version(Some(env!("CARGO_PKG_VERSION")))
        .website(Some(WEBSITE_URL))
        .website_label(Some(WEBSITE_URL))
        .icon(Some(icon))
        .build()
}

/// Replaces the native menu's default "About" item with one carrying our own
/// metadata (see `about_metadata`), and adds a "Check for Updates…" item,
/// since the updater plugin only exposes a JS API — there is no built-in
/// menu entry to trigger it. Clicking the item emits
/// `check-for-updates-requested`, which the frontend's update store listens
/// for and handles the same way as the Settings page button.
///
/// Platform placement:
/// - **macOS:** inserted into the app submenu (the one titled after the app
///   name), directly below "About", since that's where "Check for Updates…"
///   conventionally lives in native macOS apps.
/// - **Windows/Linux:** inserted into the "Help" submenu, above "About".
fn install_update_check_menu_item(app: &tauri::App) -> tauri::Result<()> {
    let handle = app.handle();
    let menu = Menu::default(handle)?;
    // `PredefinedMenuItem::about`'s `text` becomes the menu item's label
    // verbatim — it does not prepend "About" the way `Menu::default`'s own
    // item does, so that has to be spelled out here.
    let about = PredefinedMenuItem::about(
        handle,
        Some(&format!("About {APP_NAME}")),
        Some(about_metadata()),
    )?;

    let check_for_updates = MenuItem::with_id(
        handle,
        CHECK_FOR_UPDATES_MENU_ID,
        "Check for Updates…",
        true,
        None::<&str>,
    )?;

    #[cfg(target_os = "macos")]
    {
        // The app submenu is always the first item in Tauri's default macOS
        // menu (see `Menu::default`); it holds About/Services/Hide/Quit, with
        // the default About item first.
        if let Some(MenuItemKind::Submenu(app_submenu)) = menu.items()?.into_iter().next() {
            if let Some(MenuItemKind::Predefined(default_about)) =
                app_submenu.items()?.into_iter().next()
            {
                app_submenu.remove(&default_about)?;
            }
            app_submenu.insert(&about, 0)?;
            app_submenu.insert(&check_for_updates, 1)?;
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(MenuItemKind::Submenu(help_submenu)) = menu.get(HELP_SUBMENU_ID) {
            if let Some(MenuItemKind::Predefined(default_about)) =
                help_submenu.items()?.into_iter().next()
            {
                help_submenu.remove(&default_about)?;
            }
            help_submenu.insert(&check_for_updates, 0)?;
            help_submenu.insert(&about, 1)?;
        }
    }

    app.set_menu(menu)?;
    Ok(())
}

/// The official website URL for openEHR Explorer
pub const WEBSITE_URL: &str = "https://openehr-explorer.dev/";

/// Aptabase App Key injected at compile time via the `APTABASE_APP_KEY` env var.
///
/// When empty (e.g. local dev builds without the var set, or forks that have not
/// provisioned their own key) the Aptabase plugin gracefully no-ops: no events
/// are dispatched and nothing is sent over the network. The key is expected to
/// be provided in CI only — see `.github/workflows/ci.yml` — so malicious forks
/// cannot accidentally bake it into their binaries.
const APTABASE_APP_KEY: &str = match option_env!("APTABASE_APP_KEY") {
    Some(k) => k,
    None => "",
};

/// Get the application version from Cargo.toml
#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Extract the `ID` field from `os-release` content, lowercased and restricted
/// to `[a-z0-9._-]` (max 32 chars) so only a generic distro identifier (e.g.
/// `omarchy`, `ubuntu`) can ever be reported as an analytics prop.
fn parse_os_release_id(content: &str) -> Option<String> {
    let raw = content
        .lines()
        .find_map(|l| l.trim().strip_prefix("ID="))?
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .to_ascii_lowercase();
    let ok = !raw.is_empty()
        && raw.len() <= 32
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    ok.then_some(raw)
}

/// Linux distribution ID from `/etc/os-release` (`None` on other platforms).
/// Aptabase's own OS column only knows a fixed distro list, so this lets
/// `app_launched` report e.g. `omarchy` (see ADR-0018).
#[tauri::command]
fn get_linux_distro() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let content = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
        .ok()?;
    parse_os_release_id(&content)
}

/// Whether `dpkg` is on `PATH` (an executable file in any `PATH` entry).
fn dpkg_on_path(path: &std::ffi::OsStr) -> bool {
    std::env::split_paths(path).any(|dir| dir.join("dpkg").is_file())
}

/// Decide if the in-app updater can install an update on this system.
/// On Linux the updater's `.deb` flow shells out to `dpkg` (via pkexec), so a
/// `.deb`-built binary on a non-Debian system (e.g. Omarchy/Arch via the AUR
/// package) would fail. AppImages self-replace and never need dpkg.
fn self_update_supported(is_linux: bool, is_appimage: bool, has_dpkg: bool) -> bool {
    !is_linux || is_appimage || has_dpkg
}

/// Whether the in-app "Download & Install" can work here; when `false` the UI
/// tells the user to update through their package manager instead.
#[tauri::command]
fn can_self_update() -> bool {
    let has_dpkg = std::env::var_os("PATH").is_some_and(|p| dpkg_on_path(&p));
    self_update_supported(
        cfg!(target_os = "linux"),
        std::env::var_os("APPIMAGE").is_some(),
        has_dpkg,
    )
}

/// Initialize and run the desktop app, migrating stored credentials and loading
/// panic-reporting consent from settings. Flush pending analytics events on exit.
/// The caller must enter a Tokio runtime for the Aptabase plugin's background work.
///
/// # Panics
/// Panics if Tauri application construction fails, including plugin or menu setup,
/// or if the bundled About icon cannot be decoded.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Migrate any plaintext credentials from profiles.json to secure storage
    server::migrate_plaintext_credentials();

    // Seed the panic hook's consent mirror before any plugin can panic.
    crash_report::set_enabled(settings::load_settings().analytics_enabled);

    let builder = tauri::Builder::default();

    // Must be registered first. A second launch (e.g. the OS opening an
    // `openehr-explorer://` link) hands its argv to the running instance, which
    // the `deep-link` feature forwards to the deep-link plugin; all we do here
    // is bring the existing window to the front.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));

    builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_aptabase::Builder::new(APTABASE_APP_KEY)
                // Consent-gated, once per session, location only (never the
                // panic message) — see `crash_report` and ADR-0018.
                .with_panic_hook(Box::new(|client, info, _msg| {
                    if !crash_report::should_report() {
                        return;
                    }
                    let location = info
                        .location()
                        .map(|l| crash_report::sanitize_location(l.file(), l.line()))
                        .unwrap_or_else(|| "unknown".to_string());
                    let _ = client
                        .track_event("panic", Some(serde_json::json!({ "location": location })));
                }))
                .build(),
        )
        .manage(terminology::TerminologyCache::default())
        .manage(mcp::McpState::default())
        .setup(|app| {
            install_update_check_menu_item(app)?;

            // After an in-app update the app is relaunched by the updater and
            // the OS often leaves the new process behind other windows. Bring
            // it to the front on every start.
            #[cfg(desktop)]
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }

            // Installed bundles register the scheme at install time (see
            // `plugins.deep-link` in tauri.conf.json); Linux AppImages and
            // `tauri dev` builds have no installer, so register at runtime.
            #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
            if let Err(e) = app.deep_link().register_all() {
                // Not fatal: the app works without the scheme registered.
                eprintln!("could not register the openehr-explorer:// scheme: {e}");
            }

            // Optional local MCP server (OEH-189): off unless the user enabled it.
            let mcp_settings = settings::load_settings();
            if mcp_settings.mcp_enabled {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    mcp::apply(&handle, true, mcp_settings.mcp_port).await;
                });
            }

            app.on_menu_event(|app_handle, event| {
                if event.id() == CHECK_FOR_UPDATES_MENU_ID {
                    let _ = app_handle.emit("check-for-updates-requested", ());
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // App
            get_app_version,
            get_linux_distro,
            can_self_update,
            // Server
            server::list_server_profiles,
            server::save_server_profile,
            server::delete_server_profile,
            server::set_default_server_profile,
            server::test_server_connection,
            server::test_unsaved_connection,
            server::get_server_version,
            server::detect_server_type,
            server::get_credential_backend,
            // EHR
            ehr::list_ehrs,
            ehr::get_ehr_detail,
            ehr::create_ehr,
            ehr::update_ehr_status,
            ehr::delete_ehr,
            ehr::search_ehrs,
            ehr::get_directory,
            ehr::get_directory_version,
            ehr::create_directory,
            ehr::update_directory,
            ehr::delete_directory,
            ehr::get_directory_versions,
            ehr::get_directory_version_contribution,
            ehr::get_ehr_status,
            ehr::get_ehr_status_version,
            ehr::get_ehr_status_versions,
            ehr::get_ehr_status_version_contribution,
            // Composition
            composition::get_composition,
            composition::get_composition_flat,
            composition::get_composition_versions,
            composition::get_composition_version_contribution,
            composition::validate_composition,
            composition::create_composition,
            composition::update_composition,
            composition::delete_composition,
            composition::get_composition_state,
            composition::restore_composition,
            // Contribution
            contribution::get_contribution,
            // Dashboard
            dashboard::get_dashboard_counts,
            // Template
            template::list_templates,
            template::get_web_template,
            template::get_template_opt,
            template::upload_template,
            template::delete_template,
            template::retire_template,
            template::unretire_template,
            template::parse_opt_template_id,
            template::get_template_example,
            template::list_template_ids_by_tags,
            template::get_template_tags,
            template::get_term_bindings,
            // AQL Query
            query::execute_aql,
            query::list_saved_queries,
            query::save_query,
            query::delete_saved_query,
            // STORED_QUERY
            query::list_stored_queries,
            query::delete_stored_query,
            query::get_stored_query_definition,
            query::execute_stored_query,
            // Settings
            settings::get_config_dir,
            settings::get_settings,
            settings::save_settings,
            // Terminology
            terminology::lookup_code,
            terminology::describe_code,
            terminology::expand_valueset,
            terminology::validate_code,
            terminology::test_subsumption,
            tx_registry::list_tx_servers,
            tx_registry::test_tx_server,
            // MCP server
            mcp::get_mcp_status,
            mcp::get_mcp_token,
            mcp::regenerate_mcp_token,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                // Aptabase has no session-end API: session duration is the span
                // between a session's first and last event. Emit `app_exited`
                // (consent-gated, no props) so the last event marks the real
                // quit time. Force-quits/crashes skip this; see ADR-0018.
                if crash_report::is_enabled() {
                    let _ = app_handle.track_event("app_exited", None);
                }
                // Flush any pending Aptabase events before shutdown so the
                // final buffered payload is not lost. Safe no-op when the
                // plugin was initialised without a key.
                app_handle.flush_events_blocking();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_update_needs_dpkg_only_on_non_appimage_linux() {
        assert!(self_update_supported(false, false, false)); // macOS/Windows
        assert!(self_update_supported(true, true, false)); // AppImage
        assert!(self_update_supported(true, false, true)); // Debian/Ubuntu
        assert!(!self_update_supported(true, false, false)); // Arch/Omarchy .deb binary
    }

    /// `about_metadata` decodes the bundled PNG into an `Image` at runtime
    /// (via the `image-png` feature); this guards against the icon file
    /// going missing or becoming unreadable without surfacing as a panic
    /// only when a user opens the About dialog.
    #[test]
    fn about_metadata_decodes_icon() {
        let metadata = about_metadata();
        assert!(metadata.icon.is_some());
        assert_eq!(metadata.name.as_deref(), Some(APP_NAME));
    }
}

#[cfg(test)]
mod os_release_tests {
    use super::parse_os_release_id;

    #[test]
    fn parses_plain_and_quoted_id() {
        assert_eq!(
            parse_os_release_id("NAME=\"Omarchy\"\nID=omarchy\n"),
            Some("omarchy".into())
        );
        assert_eq!(
            parse_os_release_id("ID=\"Ubuntu\"\nID_LIKE=debian"),
            Some("ubuntu".into())
        );
    }

    #[test]
    fn ignores_id_like_and_rejects_bad_values() {
        assert_eq!(parse_os_release_id("ID_LIKE=arch\n"), None);
        assert_eq!(parse_os_release_id("ID=\"a b\"\n"), None);
        assert_eq!(parse_os_release_id("ID=\n"), None);
    }
}
