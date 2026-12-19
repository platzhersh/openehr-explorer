<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useServerStore } from "./stores/server";
import { useInspectorStore } from "./stores/inspector";
import { useSettingsStore } from "./stores/settings";
import { useUpdateStore } from "./stores/update";
import { useTourStore } from "./stores/tour";
import { useWhatsNewStore } from "./stores/whatsNew";
import { useAnalytics } from "./composables/useAnalytics";
import {
  classifyConnectionError,
  updateCheckResult,
  upgradedFromVersion,
} from "./lib/analyticsProps";
import { useSidebarCollapsed } from "./composables/useSidebarCollapsed";
import { isMacPlatform, pathForShortcutKey } from "./lib/navShortcuts";
import AppSidebar from "./components/AppSidebar.vue";
import ServerSwitcher from "./components/ServerSwitcher.vue";
import RequestInspector from "./components/RequestInspector.vue";
import UpdateNotification from "./components/UpdateNotification.vue";
import AnalyticsConsentDialog from "./components/AnalyticsConsentDialog.vue";
import CommandPaletteButton from "./components/CommandPaletteButton.vue";
import CommandPalette from "./components/CommandPalette.vue";
import DeepLinkDialog from "./components/DeepLinkDialog.vue";
import HeardAboutDialog from "./components/HeardAboutDialog.vue";
import ToursPreferenceDialog from "./components/ToursPreferenceDialog.vue";
import { heardAboutProps } from "./lib/attribution";
import { useDeepLinkStore } from "./stores/deepLink";
import { getCurrent, onOpenUrl } from "@tauri-apps/plugin-deep-link";
import FeatureTourOverlay from "./components/FeatureTourOverlay.vue";
import WhatsNewModal from "./components/WhatsNewModal.vue";
import DemoBanner from "./components/DemoBanner.vue";
import { IS_DEMO } from "./lib/demo";
import KeyboardShortcutsDialog from "./components/KeyboardShortcutsDialog.vue";
import { useShortcutsDialog } from "./composables/useShortcutsDialog";
import { isEditableTarget } from "./lib/shortcuts";
import { openUrl } from "@tauri-apps/plugin-opener";
import { reportFailure } from "./lib/failureReport";

// First-run consent dialog visibility. Driven by the persisted
// `analytics_consent_asked` flag: shown once, then the flag flips to true
// and the dialog never appears again.
const showAnalyticsConsent = ref(false);
const showHeardAbout = ref(false);
// Sidebar collapsed to an icon rail (Ctrl/Cmd+B, palette, or the footer toggle).
const { collapsed: sidebarCollapsed, toggle: toggleSidebar } = useSidebarCollapsed();
// Tooltip for the collapsed rail: any element carrying `data-rail-tip` gets a styled
// label to its right on hover/focus (the native `title` can't be styled or timed).
const railTip = ref<{ text: string; x: number; y: number } | null>(null);
function showRailTip(e: Event) {
  const el = (e.target as HTMLElement | null)?.closest?.<HTMLElement>("[data-rail-tip]");
  const text = el?.dataset.railTip;
  if (!el || !text) return hideRailTip();
  const rect = el.getBoundingClientRect();
  railTip.value = { text, x: rect.right + 10, y: rect.top + rect.height / 2 };
}
function hideRailTip() {
  railTip.value = null;
}
// Delegated listeners on the sidebar, covering both pointer and keyboard focus.
const sidebarEl = ref<HTMLElement | null>(null);

/** Skip link target: focus the main pane (an href="#…" would fight the router). */
function focusMain() {
  document.getElementById("main-content")?.focus();
}
const RAIL_TIP_EVENTS = ["mouseover", "focusin"] as const;
const RAIL_TIP_HIDE_EVENTS = ["mouseout", "focusout", "scroll"] as const;
onMounted(() => {
  const el = sidebarEl.value;
  if (!el) return;
  for (const name of RAIL_TIP_EVENTS) el.addEventListener(name, showRailTip);
  for (const name of RAIL_TIP_HIDE_EVENTS) el.addEventListener(name, hideRailTip, true);
});
onUnmounted(() => {
  const el = sidebarEl.value;
  if (!el) return;
  for (const name of RAIL_TIP_EVENTS) el.removeEventListener(name, showRailTip);
  for (const name of RAIL_TIP_HIDE_EVENTS) el.removeEventListener(name, hideRailTip, true);
});
// The rail can expand while a tip is showing (the hovered element goes away).
watch(sidebarCollapsed, hideRailTip);
// Ctrl/Cmd+K quick-actions palette.
const showPalette = ref(false);

function openPalette(source: "shortcut" | "sidebar") {
  showPalette.value = true;
  // Which entry point only — never anything typed into the palette.
  void analytics.track("command_palette_opened", { source });
}

// App version, fetched once on launch — feeds both the What's New gate and
// the modal's "dismiss up to this version" call.
const appVersion = ref<string | null>(null);

const route = useRoute();
const router = useRouter();
const serverStore = useServerStore();
const inspectorStore = useInspectorStore();
const settingsStore = useSettingsStore();
const updateStore = useUpdateStore();
const tourStore = useTourStore();
const whatsNewStore = useWhatsNewStore();
const analytics = useAnalytics();

// Unlisten handle for the native "Check for Updates…" menu item (see
// `install_update_check_menu_item` in the Rust backend), which emits this
// event instead of calling the updater directly — the updater plugin only
// has a JS API, so the Rust menu handler can't trigger it itself.
let unlistenMenuCheckForUpdates: UnlistenFn | null = null;
let unlistenDeepLinks: UnlistenFn | null = null;
const deepLinkStore = useDeepLinkStore();

// Ctrl/Cmd + K (command palette) and Ctrl/Cmd + B (sidebar) — no Shift/Alt.
// Returns true when the key was one of them.
function handlePlainShortcut(e: KeyboardEvent): boolean {
  if (e.shiftKey || e.altKey) return false;
  const key = e.key.toLowerCase();
  if (key === "k") {
    if (showPalette.value) showPalette.value = false;
    else openPalette("shortcut");
  } else if (key === "b") {
    // Command on macOS, Control elsewhere — Control+B is caret-left in macOS text fields.
    if (e.ctrlKey && isMacPlatform()) return false;
    toggleSidebar();
  } else {
    return false;
  }
  e.preventDefault();
  return true;
}

const shortcutsDialog = useShortcutsDialog();

// `?` opens the shortcuts list, unless it is just a character being typed or
// another modal is already on screen.
function handleHelpKey(e: KeyboardEvent): boolean {
  if (e.key !== "?" || e.metaKey || e.ctrlKey || e.altKey) return false;
  if (isEditableTarget(e.target as Element | null)) return false;
  if (document.querySelector("dialog:modal")) return false;
  e.preventDefault();
  shortcutsDialog.show();
  return true;
}

// Global keyboard shortcuts for navigation
function handleKeydown(e: KeyboardEvent) {
  if (handleHelpKey(e)) return;
  if (!e.metaKey && !e.ctrlKey) return;
  if (handlePlainShortcut(e)) return;
  // Ctrl/Cmd + Shift + D: Open Documentation
  if (e.shiftKey && e.key.toLowerCase() === "d") {
    e.preventDefault();
    openUrl("https://openehr-explorer.dev/docs.html");
    void analytics.track("documentation_opened");
    return;
  }
  // Ctrl/Cmd + 1..N: jump to the Nth sidebar tab; Ctrl/Cmd + ,: Settings
  const path = pathForShortcutKey(e.key);
  if (path) {
    e.preventDefault();
    router.push(path);
  }
}

// Emit `app_updated` on the first launch after a version change and record the
// running version so it fires once per upgrade. Uses its own
// `last_launched_version` (moved on every launch) rather than
// `last_seen_version`, which only moves when What's New is acknowledged and
// never moves while tours are disabled.
async function trackUpgrade(version: string) {
  const { last_launched_version, last_seen_version } = settingsStore.settings;
  const from = upgradedFromVersion(last_launched_version, last_seen_version, version);
  if (from) void analytics.track("app_updated", { from_version: from, to_version: version });
  if (last_launched_version !== version) {
    await settingsStore.saveSettings({
      ...settingsStore.settings,
      last_launched_version: version,
    });
  }
}

async function emitLaunchEvents() {
  // Two events fire at the start of every session:
  //
  //   1. `session_started { consent }`  — ALWAYS, regardless of consent
  //      toggle. This is the denominator used to compute opt-in rate. Its
  //      own property is only the consent value, but the Aptabase plugin
  //      adds standard system info (app version, OS, locale, webview
  //      engine) and a session ID to every event. See ADR-0018.
  //   2. `app_launched  { version, os, distro? }` — ONLY if the user has opted in.
  //      Gives us the OS/version distribution for the opt-in population.
  //
  // Deferred until after any first-run consent-dialog decision so the
  // `consent` prop on `session_started` is never "pending".
  const consent = settingsStore.settings.analytics_enabled ? "yes" : "no";
  try {
    await analytics.trackUngated("session_started", { consent });
  } catch (e) {
    console.debug("[analytics] session_started failed:", e);
  }

  // Feature telemetry — consent-gated no-op for opted-out users.
  try {
    const version = await invoke<string>("get_app_version");
    // Aptabase's OS column doesn't know every Linux distro (e.g. Omarchy shows
    // as "Linux Unknown"), so report the generic os-release ID ourselves.
    const distro = await invoke<string | null>("get_linux_distro").catch(() => null);
    analytics.track("app_launched", {
      version,
      os: navigator.platform || "unknown",
      ...(distro ? { distro } : {}),
    });
    await trackUpgrade(version);
  } catch (e) {
    console.debug("[analytics] app_launched failed:", e);
  }
}

// The consent save, so the referral answer (which can be submitted while it is
// still in flight) builds on the stored consent instead of a stale snapshot.
let consentSave: Promise<unknown> = Promise.resolve();

async function handleConsentDecision(accepted: boolean) {
  // Persist BOTH flags in the same save so we atomically record "we asked"
  // and "here's the answer". If the user accepts, `analytics_enabled` is
  // true before the next `analytics.track()` call sees it.
  //
  // Swap straight to the referral question (when it will be asked) in the same
  // tick that consent closes: the saves and launch events below are awaited,
  // and a queued link dialog or tour must not slip in during that gap.
  const askHeardAbout = accepted && !settingsStore.settings.heard_about_us_asked;
  showAnalyticsConsent.value = false;
  showHeardAbout.value = askHeardAbout;
  consentSave = settingsStore.saveSettings({
    ...settingsStore.settings,
    analytics_enabled: accepted,
    analytics_consent_asked: true,
  });
  await consentSave;
  await emitLaunchEvents();
  deepLinkStore.flushDeferredAnalytics();
  // The attribution question comes after consent is decided, only when the
  // user opted in, and ahead of What's New / tours so modals never stack.
  if (!askHeardAbout) checkWhatsNewAndTours();
}

async function finishHeardAbout(answer: { channel: string; other: string } | null) {
  showHeardAbout.value = false;
  // Wait for the consent save: the event below is consent-gated and the save
  // below must carry the stored consent answer.
  await consentSave.catch(() => undefined);
  const props = answer ? heardAboutProps(answer.channel, answer.other) : null;
  void analytics.track(props ? "heard_about_us" : "heard_about_us_skipped", props ?? undefined);
  try {
    await settingsStore.saveSettings({ ...settingsStore.settings, heard_about_us_asked: true });
  } finally {
    // A failed save must not also skip What's New and the tours for this session.
    checkWhatsNewAndTours();
  }
}

// What's New (version-gated) and the feature tours both hold off until the
// consent dialog is resolved, so we never stack two modals — see PRD-0018.
// If What's New has something to show, tours wait for it to be dismissed
// (below) rather than starting behind/alongside it.
function checkWhatsNewAndTours() {
  if (appVersion.value) {
    whatsNewStore.checkForUpdate(appVersion.value);
  }
  if (whatsNewStore.visible) {
    void analytics.track("whats_new_shown", {
      version: whatsNewStore.entries[0]?.version ?? "unknown",
      source: "auto",
    });
  } else {
    offerNextTour();
  }
}

/**
 * True once the Terminology Browser's tools can actually render — a server
 * is selected and a terminology server URL is configured (per-server, or
 * the global default). Its tour's targets (the operation tabs, "Try an
 * example") don't exist until then; see the comment on the `terminology`
 * tour in `tours.ts`.
 */
const terminologyReady = computed(
  () =>
    !!serverStore.activeServerId &&
    !!(serverStore.activeServer?.terminology_url || settingsStore.settings.terminology_server_url),
);

/**
 * Route-aware auto-start, gated on top of `tourStore.maybeAutoStart` for
 * routes whose tour targets aren't guaranteed to exist yet (currently just
 * `terminology` — see `terminologyReady`). Everything else passes straight
 * through unchanged.
 */
function maybeAutoStartRoute(name: string | null | undefined) {
  if (name === "terminology" && !terminologyReady.value) return;
  tourStore.maybeAutoStart(name);
}

// Set when the answer could not be saved: the choice made, and the folder the
// app tried to write to (only for write failures, so the user can fix it by hand).
const toursPreferenceFailure = ref<{ enabled: boolean; dir: string | null } | null>(null);

async function answerToursPreference(enabled: boolean) {
  toursPreferenceFailure.value = null;
  try {
    await tourStore.answerPreference(enabled);
  } catch (e) {
    console.error("Failed to save tours preference:", e);
    // Only the numeric OS error code is reported, never the message (it holds paths).
    const osError = Number(/os error (\d+)/i.exec(String(e))?.[1] ?? 0);
    void analytics.track("storage_error", { operation: "save_settings", os_error: osError });
    const dir = /cannot (create config dir|write) /.test(String(e))
      ? await invoke<string>("get_config_dir").catch(() => null)
      : null;
    toursPreferenceFailure.value = { enabled, dir };
    return;
  }
  void analytics.track("tours_preference", { enabled: enabled ? "yes" : "no" });
  if (enabled) offerNextTour();
}

/** The settings file can't be written: never block the app on the question. */
function continueWithoutSavingToursPreference() {
  const failure = toursPreferenceFailure.value;
  if (!failure) return;
  toursPreferenceFailure.value = null;
  tourStore.answerPreferenceForSession(failure.enabled);
  if (failure.enabled) offerNextTour();
}

/**
 * Try the app-wide intro tour first — it auto-starts once, ever, ahead of
 * any route-aware tour. Once it's been seen/skipped (or is disabled), fall
 * back to offering the current route's tour, same as before its existence.
 */
function offerNextTour() {
  // A link waiting for confirmation takes the screen first; the tour is
  // offered again once it is answered (see the `deepLinkStore.pending` watch).
  if (deepLinkStore.pending) return;
  if (!tourStore.maybeAutoStartIntro()) {
    maybeAutoStartRoute(route.name as string | undefined);
  }
}

// The terminology tour is deliberately held back by `maybeAutoStartRoute`
// until `terminologyReady` — retry it here the moment that flips true (e.g.
// the user picks a server for the first time) while still on that route, so
// the tour isn't lost simply because it wasn't ready the instant they
// navigated there.
watch(terminologyReady, (ready) => {
  if (
    ready &&
    route.name === "terminology" &&
    settingsStore.loaded &&
    !showAnalyticsConsent.value &&
    !showHeardAbout.value &&
    !whatsNewStore.visible
  ) {
    tourStore.maybeAutoStart("terminology");
  }
});

onMounted(async () => {
  // Keep the failure (don't await): it is reported once settings — and so
  // analytics consent — have loaded.
  const profilesLoad = serverStore.loadProfiles().then(
    () => null,
    (e: unknown) => e,
  );
  inspectorStore.startListening();
  serverStore.startTrackingRequests();
  // Settings must be loaded before the first analytics call so the consent
  // flag is accurate — otherwise the composable would gate on a stale default.
  await settingsStore.loadSettings();
  // First run (or upgrade from a version without the flag): raise the one-time
  // consent dialog in the same tick settings become `loaded`. The route watcher
  // starts tours as soon as `loaded` is true, and the awaits below (IPC calls,
  // slow on Windows) would otherwise leave a window where a tour starts under
  // the consent dialog.
  const needsConsent = !settingsStore.settings.analytics_consent_asked;
  showAnalyticsConsent.value = needsConsent;
  // Same for someone who accepted earlier but never answered the referral
  // question: raise it now, not after the awaited launch events, so a queued
  // link dialog can't render in between.
  const askHeardAboutAtStartup =
    !needsConsent &&
    settingsStore.settings.analytics_enabled &&
    !settingsStore.settings.heard_about_us_asked;
  showHeardAbout.value = askHeardAboutAtStartup;
  void profilesLoad.then((err) => {
    if (err === null) return;
    console.error("Failed to load server profiles:", err);
    reportFailure("startup_error", { stage: "profiles", reason: classifyConnectionError(err) });
  });
  document.addEventListener("keydown", handleKeydown);

  try {
    appVersion.value = await invoke<string>("get_app_version");
  } catch (e) {
    console.error("Failed to get app version:", e);
  }

  unlistenMenuCheckForUpdates = await listen("check-for-updates-requested", () => {
    void analytics.track("update_check_triggered", { source: "menu" });
    void updateStore.checkForUpdates().then(() => {
      void analytics.track("update_check_completed", {
        source: "menu",
        result: updateCheckResult(updateStore.status),
      });
    });
  });

  // Links that launched the app, and links opened while it runs. A link is
  // only queued here; DeepLinkDialog asks before anything is applied.
  try {
    for (const url of (await getCurrent()) ?? []) void deepLinkStore.receive(url);
    unlistenDeepLinks = await onOpenUrl((urls) => {
      for (const url of urls) void deepLinkStore.receive(url);
    });
  } catch (e) {
    console.error("Deep links unavailable:", e);
  }

  // With the consent dialog up, hold off on emitting app_launched until the
  // user has made a choice so we don't silently track the session that the
  // user might be about to opt out of.
  if (!needsConsent) {
    await emitLaunchEvents();
    // The referral question, if due, is already up and continues to What's New
    // and the tours itself once answered.
    if (!askHeardAboutAtStartup) checkWhatsNewAndTours();
  }
});

onUnmounted(() => {
  document.removeEventListener("keydown", handleKeydown);
  unlistenMenuCheckForUpdates?.();
  unlistenDeepLinks?.();
  serverStore.stopTrackingRequests();
});

// Route-aware tour: offer the destination route's tour every time the user
// navigates somewhere new, unless it's already been seen/skipped or a
// first-run dialog is currently occupying the screen.
watch(
  () => route.name,
  async (name) => {
    if (
      !settingsStore.loaded ||
      showAnalyticsConsent.value ||
      showHeardAbout.value ||
      whatsNewStore.visible ||
      deepLinkStore.pending
    )
      return;
    await nextTick();
    maybeAutoStartRoute(name as string | undefined);
  },
);

// A link dialog that was holding the tours back has been answered.
watch(
  () => deepLinkStore.pending,
  (pending) => {
    if (
      pending ||
      !settingsStore.loaded ||
      showAnalyticsConsent.value ||
      showHeardAbout.value ||
      whatsNewStore.visible
    )
      return;
    offerNextTour();
  },
);

// Once the What's New modal is dismissed, offer the next tour — it was
// held back while the modal was up (see checkWhatsNewAndTours).
watch(
  () => whatsNewStore.visible,
  (visible) => {
    if (!visible) offerNextTour();
  },
);
</script>

<template>
  <div class="app-layout">
    <a class="skip-link" href="#main-content" @click.prevent="focusMain">Skip to main content</a>
    <aside ref="sidebarEl" class="app-sidebar" :class="{ collapsed: sidebarCollapsed }">
      <div class="app-logo">
        <!-- Collapsed: the logo mark is the expand button. Expanded: wordmark + collapse button. -->
        <button
          v-if="sidebarCollapsed"
          type="button"
          class="logo-toggle"
          data-rail-tip="Expand sidebar (Ctrl/Cmd+B)"
          aria-label="Expand sidebar"
          :aria-expanded="false"
          @click="toggleSidebar"
        >
          <img class="app-logo-mark" src="/favicon.svg" alt="" />
        </button>
        <template v-else>
          <h1>openEHR Explorer</h1>
          <button
            type="button"
            class="sidebar-toggle"
            title="Collapse sidebar (Ctrl/Cmd+B)"
            aria-label="Collapse sidebar"
            :aria-expanded="true"
            @click="toggleSidebar"
          >
            <svg width="16" height="16" viewBox="0 0 20 20" fill="none" aria-hidden="true">
              <rect
                x="2.5"
                y="3.5"
                width="15"
                height="13"
                rx="2"
                stroke="currentColor"
                stroke-width="1.5"
              />
              <path d="M7.5 3.5v13" stroke="currentColor" stroke-width="1.5" />
            </svg>
          </button>
        </template>
      </div>
      <CommandPaletteButton :collapsed="sidebarCollapsed" @open="openPalette('sidebar')" />
      <ServerSwitcher :collapsed="sidebarCollapsed" @expand="toggleSidebar" />
      <AppSidebar :collapsed="sidebarCollapsed" />
    </aside>
    <!-- Hover/focus label for the collapsed icon rail; fixed so the sidebar's overflow can't clip it. -->
    <div
      v-if="railTip"
      class="rail-tip"
      role="tooltip"
      :style="{ top: railTip.y + 'px', left: railTip.x + 'px' }"
    >
      {{ railTip.text }}
    </div>
    <div class="app-content-area">
      <DemoBanner v-if="IS_DEMO" />
      <UpdateNotification v-if="!IS_DEMO" />
      <main id="main-content" class="app-main" tabindex="-1">
        <router-view />
      </main>
      <RequestInspector />
    </div>
    <AnalyticsConsentDialog
      v-if="showAnalyticsConsent"
      @accept="handleConsentDecision(true)"
      @decline="handleConsentDecision(false)"
    />
    <HeardAboutDialog
      v-if="showHeardAbout"
      @submit="finishHeardAbout($event)"
      @skip="finishHeardAbout(null)"
    />
    <WhatsNewModal v-if="whatsNewStore.visible && appVersion" :current-version="appVersion" />
    <KeyboardShortcutsDialog v-if="shortcutsDialog.open.value" />
    <ToursPreferenceDialog
      v-if="tourStore.preferencePending && !deepLinkStore.pending"
      :failure="toursPreferenceFailure"
      @accept="answerToursPreference(true)"
      @decline="answerToursPreference(false)"
      @retry="answerToursPreference(toursPreferenceFailure?.enabled ?? true)"
      @continue="continueWithoutSavingToursPreference"
    />
    <FeatureTourOverlay />
    <CommandPalette v-if="showPalette" @close="showPalette = false" />
    <!-- A launching link waits (queued in the store) until the first-run consent and
         referral questions are answered, so the two modals never stack and block each other's clicks. -->
    <DeepLinkDialog v-if="settingsStore.loaded && !showAnalyticsConsent && !showHeardAbout" />
  </div>
</template>

<style>
/* .btn, .badge, .input, .error-msg, .empty-state, etc. — a separate
   stylesheet (rather than inline here) so .storybook/preview.css can
   import the exact same file instead of duplicating it. */
@import "./styles/tokens.css";
@import "./styles/shared-utilities.css";

*,
*::before,
*::after {
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}

html {
  background: var(--color-bg);
}

body {
  font-family: var(--font-sans);
  font-size: 14px;
  color: var(--color-text);
  background: var(--color-bg);
  line-height: 1.5;
  overflow: hidden;
  height: 100vh;
}

#app {
  height: 100vh;
}

.app-layout {
  display: flex;
  height: 100vh;
}

.app-sidebar {
  width: var(--sidebar-width);
  min-width: var(--sidebar-width);
  background: var(--color-bg-secondary);
  border-right: 1px solid var(--color-border);
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  transition:
    width 0.15s,
    min-width 0.15s;
}

.app-sidebar.collapsed {
  width: var(--sidebar-width-collapsed);
  min-width: var(--sidebar-width-collapsed);
}

.app-sidebar.collapsed .app-logo {
  padding: 12px 0;
  justify-content: center;
}

.logo-toggle {
  background: none;
  border: none;
  padding: 2px;
  border-radius: var(--radius);
  cursor: pointer;
  display: flex;
}
.logo-toggle:hover,
.logo-toggle:focus-visible {
  background: var(--color-surface);
}

.sidebar-toggle {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  background: none;
  border: none;
  border-radius: var(--radius);
  color: var(--color-text-muted);
  cursor: pointer;
}
.sidebar-toggle:hover,
.sidebar-toggle:focus-visible {
  color: var(--color-primary);
  background: var(--color-surface);
}

.rail-tip {
  position: fixed;
  transform: translateY(-50%);
  z-index: 1000;
  padding: 6px 10px;
  max-width: 260px;
  background: var(--color-bg-tertiary);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.4);
  color: var(--color-text);
  font-size: 12px;
  white-space: nowrap;
  pointer-events: none;
}

.app-logo-mark {
  width: 28px;
  height: 28px;
  display: block;
}

.app-logo {
  padding: 16px;
  border-bottom: 1px solid var(--color-border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.app-logo h1 {
  font-size: 16px;
  font-weight: 600;
  color: var(--color-primary);
  letter-spacing: -0.3px;
}

.app-content-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.app-main {
  flex: 1;
  overflow: auto;
  background: var(--color-bg);
}
/* Programmatic focus target of the skip link: an inset ring, only for keyboard focus. */
.app-main:focus {
  outline: none;
}
.app-main:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: -2px;
}

.skip-link {
  position: fixed;
  top: 8px;
  left: 8px;
  z-index: 3000;
  padding: 8px 14px;
  border-radius: var(--radius);
  background: var(--color-surface);
  color: var(--color-primary);
  border: 1px solid var(--color-primary);
  font-size: 13px;
  font-weight: 600;
  text-decoration: none;
  transform: translateY(-200%);
}
.skip-link:focus {
  transform: none;
}
</style>
