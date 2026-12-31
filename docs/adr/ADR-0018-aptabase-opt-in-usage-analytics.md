# ADR-0018: Use Aptabase for Opt-In Usage Analytics

**Date:** 2026-04-07
**Status:** Proposed
**Related:** PRD-0016 (Non-Intrusive Install Tracking and Usage Analytics)

---

## Context

As openEHR Explorer grows its user base, we need lightweight usage analytics to understand which features are used, which platforms are active, and where to focus development effort. However, as a tool used in clinical/health-IT environments, analytics must be:

- **Opt-in** (not enabled by default)
- **Privacy-first** (no PII, no fingerprinting, no cookies)
- **Transparent** (users can see exactly what is tracked)
- **GDPR-compliant** (no consent = no data)
- **Non-intrusive** (no performance impact, no UI clutter)

Several analytics platforms were evaluated for Tauri desktop app compatibility.

---

## Decision

We will **use [Aptabase](https://aptabase.com) with its official Tauri plugin** for opt-in, privacy-respecting usage analytics.

### Why Aptabase

Aptabase is purpose-built for desktop and mobile apps with privacy as a core constraint:

- **Official Tauri plugin** (`tauri-plugin-aptabase`) — first-class integration, not a web analytics shim
- **Open source** — can be self-hosted if data sovereignty requirements change
- **No cookies, no fingerprinting** (per Aptabase's published policy) — compliant with GDPR/ePrivacy without a consent banner
- **Lightweight** — events are batched and sent in background, minimal performance impact
- **Free tier** — sufficient for early-stage project (up to 20K events/month)

### Consent Model

```
┌─────────────────────────────────────────────┐
│ Settings Page                               │
│                                             │
│ Analytics                                   │
│ ┌─────────────────────────────────────────┐ │
│ │ Help improve openEHR Explorer by        │ │
│ │ sharing anonymous usage data       [OFF]│ │
│ │                                         │ │
│ │ We collect feature usage counts, app    │ │
│ │ version, and platform info. No patient  │ │
│ │ data, server URLs, or personal info     │ │
│ │ is ever collected. Learn more →         │ │
│ └─────────────────────────────────────────┘ │
└─────────────────────────────────────────────┘
```

- **Default: OFF** — feature-usage events are not sent until the user explicitly enables analytics
- Consent preference persisted in the settings store (`src/stores/settings.ts`) and local config
- Toggling OFF immediately stops **all feature-usage** event collection (see the session-counter carveout below)
- No "nag" prompts — the toggle lives in Settings and is never shown as a popup

### Session-counter carveout

There is **one** event that is emitted regardless of the consent toggle:

| Event             | Props                        | When                                                                      |
| ----------------- | ---------------------------- | ------------------------------------------------------------------------- |
| `session_started` | `{ consent: "yes" \| "no" }` | Once per app launch, after the first-run consent dialog has been answered |

Rationale: we need a denominator to compute the opt-in rate. Without a ping
from opted-out sessions the project can measure "how many opted-in users are
active" but cannot answer "of everyone who runs the app, what fraction
chooses to share data?" — which is the primary signal for whether our
consent UI is clear and trustworthy, and the only way to detect if opt-in
rates collapse after a UI change.

The carveout is designed to minimise its footprint:

- **Exactly one event per launch.** Not one per action, not one per view.
- **Exactly one app-supplied prop.** `consent: "yes" | "no"` — the app adds
  nothing else: no feature usage, no URLs, no user-entered data. The
  Aptabase plugin (`tauri-plugin-aptabase` 1.0.0) attaches the same
  standard `systemProps` to _every_ event, including this one: `isDebug`,
  `osName`, `osVersion`, `locale`, `engineName`, `engineVersion`,
  `appVersion`, `sdkVersion`, plus a timestamp and a random `sessionId`
  (rotates after 4h of inactivity, not persisted). Architecture is not
  sent. The HTTP User-Agent repeats OS, engine and locale, and Aptabase's
  server necessarily receives the client IP; we cannot verify what the
  server does with it and rely on Aptabase's published policy (not stored).
  The stock plugin offers no way to suppress `systemProps` per event;
  doing so would need a fork or a custom sender and is a project-owner
  decision.
- **Deferred until consent is answered.** On a first-run session, the ping
  does not fire until the user has picked yes or no in
  `AnalyticsConsentDialog.vue`. If the user quits without answering,
  nothing is sent.
- **Explicitly disclosed.** Both the first-run consent dialog and the
  Settings page state that a single `session_started` ping fires even when
  analytics are off, and that it carries the consent choice plus the
  standard system info.
- **Implemented via a separate code path.** `useAnalytics` exposes two
  functions: `track()` (consent-gated — used by every feature event) and
  `trackUngated()` (bypasses the gate). `trackUngated` is reserved for
  `session_started` and is documented loudly so reviewers know to push
  back on any new call site.

Every other event — `app_launched`, `aql_executed`, `composition_viewed`,
etc. — remains strictly opt-in. Note that opted-out sessions still
contribute the plugin's standard `systemProps` (app version, OS, locale,
engine) via `session_started`; only app-defined props such as
`app_launched { version, os, distro? }` and feature events are consent-gated.

### Implementation

**Analytics composable (`src/composables/useAnalytics.ts`):**

```typescript
import { trackEvent } from "@aptabase/tauri";
import { useSettingsStore } from "@/stores/settings";

export function useAnalytics() {
  const settings = useSettingsStore();

  function track(event: string, props?: Record<string, string | number>) {
    if (!settings.analyticsEnabled) return;
    trackEvent(event, props);
  }

  return { track };
}
```

All analytics calls go through this composable. If consent is not given, `track()` is a no-op.

**Plugin registration (`src-tauri/src/lib.rs`):**

```rust
tauri::Builder::default()
    .plugin(tauri_plugin_aptabase::Builder::new("<app-key>").build())
    // ... other plugins
```

The Aptabase plugin initializes but only sends events when the frontend explicitly calls `trackEvent()` — which is gated behind the consent check.

### Local development: separate dev Aptabase app

To avoid polluting the production dashboard with developer clicks, local dev
builds target a **separate Aptabase project** rather than the production one.
Both projects live in the same Aptabase account on the free tier; the only
difference is the app key.

| Environment                 | App key source                               | Project name           |
| --------------------------- | -------------------------------------------- | ---------------------- |
| Production release binaries | `secrets.APTABASE_APP_KEY` in GitHub Actions | `openehr-explorer`     |
| Local `npm run tauri dev`   | `.env.analytics.local` (gitignored)          | `openehr-explorer-dev` |

Rationale:

- **Clean metrics.** Real-user feature-adoption data isn't drowned out by
  developers repeatedly clicking "Run AQL" during debugging.
- **No infrastructure.** Cheaper and simpler than self-hosting Aptabase via
  Docker or wiring up `A-DEV-*` local keys. Two free-tier projects cost
  nothing and take about 60 seconds to provision.
- **Same code path.** Dev and prod binaries exercise the exact same
  `tauri-plugin-aptabase` integration — we're not conditionally compiling
  instrumentation out or stubbing the transport, so regressions in the
  analytics pipeline surface during development, not after release.
- **Key is never committed.** The dev key lives in `.env.analytics.local` at
  the repo root. `*.local` is already covered by `.gitignore`, so the file
  is invisible to git. The `npm run dev:analytics` script sources this file
  before invoking `tauri dev`, and falls back to an empty key (plugin
  auto-disables) if the file is missing — so cloning the repo and running
  `npm run dev:analytics` never surprises a new contributor with network
  traffic.

See `scripts/dev-with-analytics.sh` for the wrapper and
`README.md` for the one-time setup steps.

### Event Schema

Events are deliberately coarse-grained to avoid accidental PII collection.
The `Gated?` column indicates whether the event is suppressed when
`analytics_enabled` is `false` — every event except `session_started` is
gated; see the **Session-counter carveout** section above.

| Event                                       | Gated? | Properties                                                                                                                                                                                                                                                                                 | Purpose                                                                                                                                                                                                                     |
| ------------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `session_started`                           | **no** | `consent` (`yes`/`no`), plus plugin `systemProps` as on every event                                                                                                                                                                                                                        | Total session count + opt-in rate denominator                                                                                                                                                                               |
| `app_launched`                              | yes    | `version`, `os`, `distro` (Linux only; the `ID` from `/etc/os-release`, e.g. `omarchy`, sanitized to `[a-z0-9._-]`)                                                                                                                                                                        | Platform distribution among opt-in users; `distro` fills the gap where Aptabase's OS column shows unrecognized distros as "Linux Unknown"                                                                                   |
| `app_exited`                                | yes    | — (sent by the Rust backend on exit, gated by the Rust consent mirror)                                                                                                                                                                                                                     | Aptabase has no session-end API; session duration = last event − first event, so this marks the real quit time. Not sent on force-quit/crash                                                                                |
| _all other gated events_                    | yes    | `server_type` (auto-attached by `track()` from the active profile when one exists, so `app_launched` only carries it once profiles have loaded; an explicit `server_type` prop, as on `server_connected` or an in-flight write captured at start, overrides it; enum only, never URL/name) | Usage breakdown by CDR platform                                                                                                                                                                                             |
| `server_connected`                          | yes    | `server_type`, `auth_method` (`none`/`basic`/`bearer`), `server_version` (CDR `major.minor` only, when reported)                                                                                                                                                                           | CDR platform and release usage                                                                                                                                                                                              |
| `server_connection_failed`                  | yes    | `server_type`, `auth_method`, `reason` (`auth`/`not_found`/`tls`/`timeout`/`network`/`server_error`/`other`)                                                                                                                                                                               | Onboarding/compatibility failures by CDR. Reason is derived from the error, never the message                                                                                                                               |
| `server_connection_tested`                  | yes    | `server_type`, `auth_method`, `outcome`, `reason` (on error)                                                                                                                                                                                                                               | Test Connection button in the profile form                                                                                                                                                                                  |
| `server_type_detected`                      | yes    | `server_type`, `confidence`                                                                                                                                                                                                                                                                | Auto-detect button in the profile form                                                                                                                                                                                      |
| `api_error`                                 | yes    | `server_type`, `category` (`ehr`/`composition`/`directory`/`contribution`/`query`/`template`/`admin`/`other`), `method`, `status_class` (`4xx`/`5xx`/`network`)                                                                                                                            | Which CDRs fail on which endpoint family. Deduped per tuple and capped at 20 per session; derived from the request log, no URLs/IDs/messages                                                                                |
| `update_failed`                             | yes    | `stage` (`check`/`install`/`relaunch`), `reason` (as `server_connection_failed`)                                                                                                                                                                                                           | Updater failures that are otherwise only shown in the UI. Deduped, shared cap of 10 per session with the two events below                                                                                                   |
| `credential_error`                          | yes    | `operation` (`store`/`read`), `backend` (`os_keychain`/`encrypted_file`/`unknown`)                                                                                                                                                                                                         | Keychain / encrypted-file failures when saving a profile or reading stored secrets                                                                                                                                          |
| `startup_error`                             | yes    | `stage` (`profiles`), `reason`                                                                                                                                                                                                                                                             | Profile load failure at launch (e.g. corrupt `profiles.json`); reported once settings, and so consent, have loaded                                                                                                          |
| `server_profile_created`                    | yes    | `server_type`, `auth_method`, `has_api_path_prefix` (`yes`/`no`)                                                                                                                                                                                                                           | New profile writes by CDR platform; non-standard deployments                                                                                                                                                                |
| `server_profile_updated`                    | yes    | `server_type`, `auth_method`, `has_api_path_prefix`                                                                                                                                                                                                                                        | Profile-edit activity                                                                                                                                                                                                       |
| `server_profile_deleted`                    | yes    | —                                                                                                                                                                                                                                                                                          | Profile churn                                                                                                                                                                                                               |
| `deep_link_opened`                          | yes    | `action` (`open-query`/`add-server`/`add-sandbox`/`open-collection`), `src` (one of `badge`/`share`/`readme`/`docs`/`vendor-docs`/`course`/`hackathon`/`forum`, else `other`, or `none`)                                                                                                   | Which growth loops bring people in (OEH-178). Counted when a link is received, before the user confirms; never the link's content. A link that launches the app before consent is answered is counted once consent is given |
| `deep_link_applied` / `deep_link_dismissed` | yes    | `action`, `src` (as `deep_link_opened`)                                                                                                                                                                                                                                                    | What happens after a link is received: confirmed and done, or cancelled. With `deep_link_opened` this gives the confirm rate per loop (OEH-178). Never the link's content                                                   |
| `deep_link_failed`                          | yes    | `reason` (`invalid_link` / `apply_failed`); `action`, `src` when the link parsed                                                                                                                                                                                                           | Broken links in the wild and downloads or imports that fail. An unparseable link sends no action, source or text                                                                                                            |
| `heard_about_us`                            | yes    | `channel` (fixed list), `other` (≤ 80 chars the user typed, only for the "Somewhere else" choice)                                                                                                                                                                                          | One-time optional first-run question, asked after consent and skippable (OEH-178). The single place free text is allowed, because the user writes and sends it knowingly                                                    |
| `heard_about_us_skipped`                    | yes    | —                                                                                                                                                                                                                                                                                          | The first-run question was closed without an answer; with `heard_about_us` this gives the answer rate                                                                                                                       |
| `ehr_browsed`                               | yes    | —                                                                                                                                                                                                                                                                                          | Feature adoption                                                                                                                                                                                                            |
| `ehr_created`                               | yes    | `outcome` (`success`/`error`)                                                                                                                                                                                                                                                              | Write workflow adoption and failure rate                                                                                                                                                                                    |
| `ehr_deleted`                               | yes    | `outcome`                                                                                                                                                                                                                                                                                  | Destructive-action signal                                                                                                                                                                                                   |
| `ehr_searched`                              | yes    | `via` (`search_box`/`filter_modal`/`chip_removed`)                                                                                                                                                                                                                                         | Search-feature discovery; text search vs. Filters modal                                                                                                                                                                     |
| `ehr_tab_viewed`                            | yes    | `tab` (`detail`/`directory`/`status`/`compositions`/`json`/`contributions`)                                                                                                                                                                                                                | Which EHR detail tabs get used                                                                                                                                                                                              |
| `ehr_status_version_viewed`                 | yes    | `mode` (`version`/`at_time`)                                                                                                                                                                                                                                                               | EHR_STATUS history adoption                                                                                                                                                                                                 |
| `ehr_status_updated`                        | yes    | `outcome` (`success`/`error`)                                                                                                                                                                                                                                                              | EHR_STATUS editor adoption and failure rate                                                                                                                                                                                 |
| `ehr_list_sorted`                           | yes    | `field` (`time_created`/`ehr_id`/`system_id`)                                                                                                                                                                                                                                              | EHR list sorting adoption                                                                                                                                                                                                   |
| `directory_created`                         | yes    | `editor` (`tree`/`json`)                                                                                                                                                                                                                                                                   | DIRECTORY writes; tree vs. raw-JSON editor                                                                                                                                                                                  |
| `directory_updated`                         | yes    | `editor` (`tree`/`json`)                                                                                                                                                                                                                                                                   | DIRECTORY writes; tree vs. raw-JSON editor                                                                                                                                                                                  |
| `directory_history_viewed`                  | yes    | `mode` (`revision`/`at_time`)                                                                                                                                                                                                                                                              | DIRECTORY version-history adoption                                                                                                                                                                                          |
| `contribution_viewed`                       | yes    | `from` (`composition_version`/`ehr_status`/`ehr_contributions_tab`/`manual_lookup`/`other`)                                                                                                                                                                                                | Which entry point leads to the Contribution viewer                                                                                                                                                                          |
| `composition_viewed`                        | yes    | `format` (`pretty`/`json`/`flat`)                                                                                                                                                                                                                                                          | Preferred viewing format                                                                                                                                                                                                    |
| `composition_created`                       | yes    | `outcome`                                                                                                                                                                                                                                                                                  | Write workflow adoption and failure rate                                                                                                                                                                                    |
| `composition_edited`                        | yes    | `outcome`                                                                                                                                                                                                                                                                                  | Write workflow adoption and failure rate                                                                                                                                                                                    |
| `composition_deleted`                       | yes    | `outcome`                                                                                                                                                                                                                                                                                  | Destructive-action signal                                                                                                                                                                                                   |
| `composition_validated`                     | yes    | `outcome` (`valid`/`invalid`/`error`)                                                                                                                                                                                                                                                      | Validate-without-saving adoption (Better Platform)                                                                                                                                                                          |
| `composition_restored`                      | yes    | `outcome`                                                                                                                                                                                                                                                                                  | Undo-delete adoption                                                                                                                                                                                                        |
| `composition_version_viewed`                | yes    | `mode` (`list`/`open`)                                                                                                                                                                                                                                                                     | Version-history adoption                                                                                                                                                                                                    |
| `aql_executed`                              | yes    | `outcome`, `row_count` (`0`/`1-10`/`11-100`/`100+`, success only), `duration` (`<100ms`/`<1s`/`<5s`/`5s+`)                                                                                                                                                                                 | Feature adoption; slow or failing queries per CDR. Never the query text                                                                                                                                                     |
| `aql_query_saved`                           | yes    | —                                                                                                                                                                                                                                                                                          | Query-library engagement                                                                                                                                                                                                    |
| `aql_query_loaded`                          | yes    | —                                                                                                                                                                                                                                                                                          | Query reuse                                                                                                                                                                                                                 |
| `aql_query_deleted`                         | yes    | —                                                                                                                                                                                                                                                                                          | Query-library cleanup                                                                                                                                                                                                       |
| `aql_stored_query_deleted`                  | yes    | `outcome` (`success`/`error`)                                                                                                                                                                                                                                                              | Admin-API stored query deletion (OEH-40)                                                                                                                                                                                    |
| `aql_results_exported`                      | yes    | —                                                                                                                                                                                                                                                                                          | CSV export usage                                                                                                                                                                                                            |
| `aql_results_copied`                        | yes    | —                                                                                                                                                                                                                                                                                          | Results copied to clipboard                                                                                                                                                                                                 |
| `template_inspected`                        | yes    | `view` (`tree`/`opt`/`json`/`flat`/`example`)                                                                                                                                                                                                                                              | Feature adoption; preferred template view                                                                                                                                                                                   |
| `template_example_shown`                    | yes    | `format` (`json`/`xml`/`flat`/`structured`)                                                                                                                                                                                                                                                | Example tab usage; preferred example format                                                                                                                                                                                 |
| `template_list_sorted`                      | yes    | `field` (`created_timestamp`/`template_id`/`concept`)                                                                                                                                                                                                                                      | Template list sorting adoption                                                                                                                                                                                              |
| `compose_started_from_template`             | yes    | —                                                                                                                                                                                                                                                                                          | Start of the template → composition funnel                                                                                                                                                                                  |
| `terminology_query_run`                     | yes    | `operation` (`lookup`/`expand`/`validate`/`subsumes`), `source` (`manual`/`example`/`deep_link`/`from_expansion`/`preset`/`property`/`template_modal`), `outcome` (`success`/`error`), `system` (a known shortcut such as `snomed-ct`, else `other`; omitted for `expand`)                 | Terminology Browser usage, entry points, and failure rate                                                                                                                                                                   |
| `terminology_server_tested`                 | yes    | `outcome`                                                                                                                                                                                                                                                                                  | Terminology server configuration                                                                                                                                                                                            |
| `terminology_template_link_followed`        | yes    | —                                                                                                                                                                                                                                                                                          | Template Bound Concepts → Terminology Browser link                                                                                                                                                                          |
| `template_uploaded`                         | yes    | `outcome`                                                                                                                                                                                                                                                                                  | Template-management writes and failure rate                                                                                                                                                                                 |
| `template_lifecycle_changed`                | yes    | `action` (`delete`/`retire`/`unretire`), `outcome`                                                                                                                                                                                                                                         | Template lifecycle management                                                                                                                                                                                               |
| `settings_saved`                            | yes    | `check_updates_on_startup`, `tours_enabled`, `custom_terminology_server`, `send_user_agent`, `snippet_attribution`, `analytics_enabled` (each `yes`/`no`; resulting state, never the URL)                                                                                                  | Which settings people run with                                                                                                                                                                                              |
| `settings_save_failed`                      | yes    | none                                                                                                                                                                                                                                                                                       | Whether saving settings fails                                                                                                                                                                                               |
| `settings_config_dir_opened`                | yes    | none                                                                                                                                                                                                                                                                                       | Whether people open the config folder                                                                                                                                                                                       |
| `update_check_completed`                    | yes    | `source` (`menu`/`settings`/`palette`), `result` (`available`/`up_to_date`/`error`/`unknown`)                                                                                                                                                                                              | Manual update-check outcome                                                                                                                                                                                                 |
| `update_install_clicked`                    | yes    | `from_version`, `to_version` (version strings)                                                                                                                                                                                                                                             | Update funnel: Download & Install clicked (fired before the download starts)                                                                                                                                                |
| `app_updated`                               | yes    | `from_version`, `to_version` (version strings)                                                                                                                                                                                                                                             | Update funnel: first launch after a version change; not sent on fresh install or same-version relaunch                                                                                                                      |
| `tour_started`                              | yes    | `tour_id`                                                                                                                                                                                                                                                                                  | Tour completion-rate denominator                                                                                                                                                                                            |
| `documentation_opened`                      | yes    | —                                                                                                                                                                                                                                                                                          | Docs engagement (shortcut + sidebar + Settings terminology link)                                                                                                                                                            |
| `guides_opened`                             | yes    | —                                                                                                                                                                                                                                                                                          | Guides engagement (shortcut + sidebar + command palette)                                                                                                                                                                    |
| `inspector_toggled`                         | yes    | `state` (`collapsed`/`half`/`expanded`)                                                                                                                                                                                                                                                    | Request-inspector usage                                                                                                                                                                                                     |
| `sandbox_preset_used`                       | yes    | `preset`: fixed preset id; `via`: `link`/`menu`/`welcome`                                                                                                                                                                                                                                  | Which sandboxes get used, and whether people arrive by a deep link, the Add Server menu or the empty-state card (OEH-175)                                                                                                   |
| `inspector_snippet_copied`                  | yes    | `language`: curl \| oehrpy \| requests \| fetch                                                                                                                                                                                                                                            | "Copy as code" usage                                                                                                                                                                                                        |
| `inspector_cleared`                         | yes    | —                                                                                                                                                                                                                                                                                          | Request-log clearing                                                                                                                                                                                                        |
| `server_switched`                           | yes    | `server_type`                                                                                                                                                                                                                                                                              | Multi-server usage                                                                                                                                                                                                          |
| `panel_search_used`                         | yes    | `view` (`template`/`composition`/`ehr`), `tab` (the open tab, e.g. `tree`/`opt`/`json`/`flat` or `pretty`/`json`/`flat`/`versions`)                                                                                                                                                        | In-panel search (Ctrl/Cmd+F) adoption, per view tab                                                                                                                                                                         |
| `command_palette_opened`                    | yes    | `source`: `shortcut` \| `sidebar`                                                                                                                                                                                                                                                          | Command palette (Ctrl/Cmd+K) discoverability: keyboard vs. the sidebar button                                                                                                                                               |
| `command_palette_command_run`               | yes    | `command`: fixed command id (`go:/aql`, `ehr:search`, `query:run`, `server:switch`, …); never the typed search term, ID, or the picked query/server. A recent EHR or template reports only `recent:ehr` / `recent:template`, not its ID                                                    | Which palette commands are worth keeping or adding                                                                                                                                                                          |

### Crash and error reports (OEH-101)

Crashes and unexpected errors are reported as ordinary Aptabase events, using
the plugin's `with_panic_hook` (Rust) and `window` `error` /
`unhandledrejection` listeners plus `app.config.errorHandler` (frontend). This
needs no beta API; Aptabase's newer `trackError` (stack traces, persisted
fatal reports) can replace it once the Tauri plugin exposes it.

| Event              | Gated? | Properties                                                       | Source                                            |
| ------------------ | ------ | ---------------------------------------------------------------- | ------------------------------------------------- |
| `panic`            | yes    | `location` (scrubbed `file:line`)                                | Rust panic hook (`src-tauri/src/crash_report.rs`) |
| `js_error`         | yes    | `kind` (error class enum), `location` (scrubbed `basename:line`) | `src/lib/errorReport.ts`                          |
| `promise_rejected` | yes    | `kind`, `location` (scrubbed `basename:line`)                    | `src/lib/errorReport.ts`                          |

- **Consent:** strictly opt-in, no carve-out. The Rust panic hook sits below the
  frontend gate, so `crash_report` keeps an atomic mirror of `analytics_enabled`,
  seeded at startup and refreshed in `save_settings`.
- **Never the message.** Panic and error messages routinely embed server URLs,
  EHR IDs, AQL or JSON fragments. `kind` is mapped to a fixed enum
  (`Error`/`TypeError`/…/`string`/`object`/`other`); `location` is scrubbed
  per source. Rust `panic`: the last three components of a relative path or
  cargo-registry dependency path; any other absolute path becomes `unknown`.
  Frontend `js_error` / `promise_rejected`: the file basename plus line only
  (`scrubLocation()`), whatever the original path. Either way, local usernames
  never leave the machine.
- **Quota protection:** one `panic` per session; frontend events are deduped by
  (event, kind, location) and capped at 10 per session. The consent check runs
  before the limiter, so opted-out errors never consume the budget.
- App version, OS name/version, locale and webview engine arrive on every
  event via the plugin's built-in `systemProps` (not architecture).

**Hard rules:**

- Never include free-text fields (query text, template names, server URLs)
- Never include identifiers (EHR IDs, composition UIDs, user names)
- Never include clinical data of any kind
- Property values are always from a known enum or a version string

---

## Consequences

### Positive

- Feature usage data informs development priorities (e.g., "nobody uses FLAT format view" or "80% of users connect to EHRBase")
- Platform distribution data helps allocate testing and packaging effort
- Privacy-first design means no legal exposure and no user trust concerns
- Open-source tool (Aptabase) aligns with the project's open-source values
- Self-hosting option available if the project is adopted by organizations with strict data policies

### Negative

- **Opt-in means low sample rates initially:** Most users won't toggle analytics on. This is acceptable — even 10-20% opt-in provides directional data, and we prioritize trust over completeness.
- **Aptabase dependency:** Adds a third-party service dependency. Mitigated by: the plugin is open source, events are non-critical (app works fine without them), and we can self-host if the service changes terms.
- **Free tier limits (20K events/month):** Sufficient for current scale. If exceeded, either self-host or upgrade — a good problem to have.

### Neutral

- Aptabase's hosted dashboard provides basic visualizations; no custom analytics infrastructure needed
- The analytics composable pattern adds ~20 lines of code to the codebase
- Events are batched and sent asynchronously — no UI thread impact

---

## Alternatives Considered

1. **PostHog:** Feature-rich but designed for web apps. The Tauri integration is unofficial (web SDK shimmed via webview). Heavier than needed, and the free tier has a 1M event limit that could create unexpected costs at scale.

2. **Plausible Analytics:** Excellent for websites, but designed around page views and referrers — not a natural fit for desktop app feature tracking. No official Tauri plugin.

3. **Custom telemetry endpoint (Cloudflare Worker + D1/R2):** Full control, but requires building and maintaining an analytics pipeline, dashboard, and data retention policies. Premature for the project's current stage.

4. **No analytics (rely on GitHub issues and community feedback):** Status quo. Provides qualitative feedback but no quantitative data on feature usage or platform distribution. Community feedback is biased toward power users and bug reporters.

5. **Matomo:** Self-hosted option with strong privacy. But designed for web analytics (sessions, page views), not desktop app events. Would require significant adaptation.

---

## References

- [Aptabase — Privacy-First Analytics for Apps](https://aptabase.com)
- [Aptabase Tauri Plugin](https://github.com/aptabase/tauri-plugin-aptabase)
- [Aptabase Self-Hosting Guide](https://github.com/aptabase/aptabase)
- PRD-0016: Non-Intrusive Install Tracking and Usage Analytics
- ADR-0017: Use Tauri Updater Plugin with GitHub Releases
