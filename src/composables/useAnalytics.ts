/**
 * useAnalytics — thin wrapper around the `tauri-plugin-aptabase` track_event
 * command with consent gating.
 *
 * Per ADR-0018, all analytics events are:
 *   1. Opt-in only. If `settings.analyticsEnabled` is false this is a no-op.
 *   2. Routed through a single choke-point so it's easy to audit every call
 *      site and guarantee no PII ever leaks.
 *   3. Coarse-grained: only strings/numbers from a known enum or a version
 *      string are permitted in the properties payload.
 *
 * We talk to the Rust plugin directly via `invoke("plugin:aptabase|track_event")`
 * rather than pulling in `@aptabase/tauri` because the published npm package
 * still targets `@tauri-apps/api ^1.0.0` (this project is on 2.x). Talking to
 * the plugin over IPC sidesteps that peer-dep conflict — the command shape is
 * stable and documented.
 *
 * If the Aptabase app key was not injected at build time the Rust plugin
 * disables itself and every `track_event` call becomes a server-side no-op,
 * so this composable is always safe to call regardless of build configuration.
 */

import { invoke } from "@tauri-apps/api/core";
import { useSettingsStore } from "../stores/settings";
import { useServerStore } from "../stores/server";

/** Allowed property value types — enforced by Aptabase. */
export type AnalyticsPropValue = string | number;
export type AnalyticsProps = Record<string, AnalyticsPropValue>;

/**
 * Known event names — enumerated so call sites cannot invent ad-hoc events
 * that might accidentally leak data.
 *
 * Guidelines for adding new events:
 *   - Prefer writes/destructive actions over navigation. Reads fire many
 *     times per session and blow the Aptabase free-tier quota (20k/month).
 *   - Names are snake_case, subject_verb order (`ehr_created`, not
 *     `create_ehr`).
 *   - Props MUST be from a fixed enum or a version string. Never free text
 *     the user typed (query bodies, server URLs, IDs, …).
 */
export type AnalyticsEvent =
  // --- app lifecycle ---
  /**
   * `session_started` is the ONE event that is NOT gated on the consent
   * toggle — see `trackUngated` below and ADR-0018 for the rationale. It
   * fires once per launch with a single `consent: "yes" | "no"` prop so we
   * can compute the opt-in rate and see total session counts. The app adds
   * no other props; the Aptabase plugin attaches its standard system info
   * (app version, OS, locale, webview engine) to every event.
   */
  | "session_started"
  | "app_launched"
  // `app_updated { from_version, to_version }` fires once on the first launch
  // after a version change (never on fresh install / same-version relaunch).
  | "app_updated"
  // `app_exited` is emitted by the Rust backend on `RunEvent::Exit` (consent-
  // gated via the Rust consent mirror, no props) so Aptabase session duration
  // reflects the real quit time. Listed here for the audit trail; the frontend
  // never sends it.
  | "app_exited"
  // --- crash / error reports (ADR-0018). Consent-gated, deduped, capped per
  // session. Props: `kind` (fixed enum) + `location` (scrubbed `file:line`);
  // never the error message. Rust panics emit a `panic` event from the
  // backend with only `location` (see `src-tauri/src/crash_report.rs`).
  | "js_error"
  | "promise_rejected"
  // CDR request errors (OEH-154). Props: `server_type`, `category` (fixed
  // endpoint enum), `method`, `status_class` (4xx | 5xx | network). Deduped on
  // that tuple and capped per session; never URLs, IDs or messages.
  | "api_error"
  // Failures shown in the UI but not crashes (OEH-171). Props are fixed enums:
  // `update_failed` { stage, reason }, `credential_error` { operation, backend },
  // `startup_error` { stage, reason }. Deduped and capped per session.
  | "update_failed"
  | "credential_error"
  | "startup_error"
  // Local persistence failures (profile save etc.). Props: `operation` (fixed
  // enum) and `os_error` (numeric OS code, 0 if none); never paths or messages.
  | "storage_error"
  // --- server ---
  | "server_connected"
  | "server_connection_failed"
  | "server_connection_tested"
  // Auto-detect result. Props: `server_type`, `confidence` (fixed enums only).
  | "server_type_detected"
  | "server_profile_created"
  // A sandbox preset was set up (OEH-175). `preset`: fixed `SandboxPresetId`;
  // `via`: `link` | `menu` | `welcome` (how it was picked).
  | "sandbox_preset_used"
  | "server_profile_updated"
  | "server_profile_deleted"
  // --- dashboard (OEH-17) ---
  | "dashboard_viewed"
  | "dashboard_refreshed"
  // --- EHR ---
  | "ehr_browsed"
  | "ehr_created"
  | "ehr_deleted"
  | "ehr_searched"
  | "ehr_tab_viewed"
  | "ehr_status_version_viewed"
  // EHR_STATUS edited (OEH-16). `outcome`: `success` | `error`. Never the subject.
  | "ehr_status_updated"
  | "ehr_list_sorted"
  // --- DIRECTORY (OEH-27) ---
  | "directory_created"
  | "directory_updated"
  | "directory_deleted"
  | "directory_history_viewed"
  // --- composition ---
  | "composition_viewed"
  | "composition_created"
  | "composition_edited"
  | "composition_deleted"
  | "composition_validated"
  | "composition_restored"
  | "composition_version_viewed"
  // --- contribution ---
  | "contribution_viewed"
  // --- AQL ---
  | "aql_executed"
  | "aql_query_saved"
  // A share link was copied (OEH-176). No props; never the query.
  | "aql_query_shared"
  // Saved queries exported as a collection file (OEH-179). No props.
  | "aql_collection_exported"
  | "aql_query_loaded"
  | "aql_query_deleted"
  | "aql_results_exported"
  | "aql_results_copied"
  | "aql_stored_query_viewed"
  | "aql_stored_query_executed"
  // A stored query version was deleted (OEH-40). `outcome`: `success` | `error`.
  | "aql_stored_query_deleted"
  // --- template ---
  | "template_inspected"
  | "template_uploaded"
  | "template_lifecycle_changed"
  | "template_opt_exported"
  | "template_example_shown"
  | "template_list_sorted"
  | "compose_started_from_template"
  // --- terminology ---
  | "terminology_query_run"
  | "terminology_server_tested"
  | "terminology_template_link_followed"
  // --- settings / engagement ---
  | "settings_saved"
  // Saving settings threw. No props (never the error message).
  | "settings_save_failed"
  // "Open Directory" for the config folder clicked in Settings. No props.
  | "settings_config_dir_opened"
  | "documentation_opened"
  // The website's guides were opened (sidebar, palette or shortcut). No props.
  | "guides_opened"
  // A `openehr-explorer://` link was received (OEH-178). Props: `action`
  // (fixed enum) and `src` (a tag from the fixed `KNOWN_SOURCES` list, else "other").
  | "deep_link_opened"
  // What happened to that link (OEH-178 funnel): `deep_link_applied` (confirmed
  // and done), `deep_link_dismissed` (cancelled), both with `action` and `src`
  // as above; `deep_link_failed` with `reason` (`invalid_link` | `apply_failed`)
  // plus `action` and `src` when the link parsed. Never the query, URL or name.
  | "deep_link_applied"
  | "deep_link_dismissed"
  | "deep_link_failed"
  // The optional first-run "How did you hear about us?" answer (OEH-178).
  // Props: `channel` (fixed enum); `other` (<= 80 chars the user typed, only
  // for the "other" choice). The one place free text is allowed, and only
  // because the user wrote and sent it knowingly.
  | "heard_about_us"
  // The question was skipped or closed without an answer. No props.
  | "heard_about_us_skipped"
  | "inspector_toggled"
  // `language`: curl | oehrpy | requests | fetch (OEH-177).
  | "inspector_snippet_copied"
  | "inspector_cleared"
  | "server_switched"
  // Command palette (Ctrl/Cmd+K). `command_palette_opened { source }`:
  // `shortcut` | `sidebar`. `command_palette_command_run { command }`: the fixed
  // command id (e.g. `go:/aql`, `ehr:search`); never what was typed or picked.
  | "command_palette_opened"
  | "command_palette_command_run"
  | "panel_search_used"
  | "update_check_triggered"
  | "update_check_completed"
  // Download & Install clicked in the update banner. Props: `from_version`,
  // `to_version`. Fired before the download starts.
  | "update_install_clicked"
  // --- feature tours / What's New (PRD-0018) ---
  /**
   * `tour_skipped` includes a `step_index` prop (0-based) — a small
   * bounded integer, not free text — so we can see how far into a tour
   * people typically get before dismissing it.
   */
  | "tour_started"
  | "tour_completed"
  | "tour_skipped"
  | "tour_replayed"
  | "whats_new_shown"
  | "whats_new_tour_link_clicked"
  | "tours_reset"
  | "tours_preference";

export function useAnalytics() {
  const settings = useSettingsStore();

  /**
   * Send an event to Aptabase via the Rust plugin, IF the user has opted
   * in. Drops silently otherwise. This is what nearly every call site in
   * the app should use — `ehr_created`, `aql_executed`, and so on.
   */
  async function track(event: AnalyticsEvent, props?: AnalyticsProps): Promise<void> {
    // Consent gate — if the user has not opted in, drop the event on the floor.
    if (!settings.settings.analytics_enabled) return;
    // Attach the active CDR platform type (enum only — never URL/host/name) so
    // usage can be broken down by CDR. Explicit props win; omitted when no
    // server is active. Deliberately NOT added to `trackUngated`.
    const serverType = useServerStore().activeServer?.server_type;
    await sendEvent(event, serverType ? { server_type: serverType, ...props } : props);
  }

  /**
   * Send an event to Aptabase REGARDLESS of the consent toggle.
   *
   * This deliberately bypasses the consent gate and must be used for
   * `session_started` only, which fires exactly once per launch with a
   * `consent: "yes" | "no"` prop. The event exists so we can see the
   * denominator ("how many total sessions happened?") and compute an
   * opt-in rate. Opted-out users therefore send exactly ONE anonymous
   * event per launch whose only app-supplied prop is `consent` (no feature
   * usage, no IDs, no URLs). The plugin still attaches standard system info
   * and a random session ID, as it does to every event.
   *
   * See ADR-0018 "Consent model" for the rationale and the wording of
   * the user-facing disclosure.
   */
  async function trackUngated(event: AnalyticsEvent, props?: AnalyticsProps): Promise<void> {
    await sendEvent(event, props);
  }

  async function sendEvent(event: AnalyticsEvent, props?: AnalyticsProps): Promise<void> {
    try {
      await invoke("plugin:aptabase|track_event", {
        name: event,
        props: props ?? null,
      });
    } catch (err) {
      // Analytics must NEVER break the UI. Log and move on.
      // eslint-disable-next-line no-console
      console.debug("[analytics] track_event failed:", err);
    }
  }

  return { track, trackUngated };
}
