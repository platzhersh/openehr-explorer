<script setup lang="ts">
import InfoTip from "../components/InfoTip.vue";
import CollapsibleSection from "../components/CollapsibleSection.vue";
import { ref, nextTick, onMounted, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import type { PaletteCommand } from "../lib/commandPalette";
import { usePaletteCommands } from "../composables/usePaletteCommands";
import { invoke } from "@tauri-apps/api/core";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { useSettingsStore, type GlobalSettings } from "../stores/settings";
import { useUpdateStore } from "../stores/update";
import { useTourStore } from "../stores/tour";
import { APP_INTRO_TOUR_ID } from "../lib/tours";
import { useWhatsNewStore } from "../stores/whatsNew";
import { useAnalytics } from "../composables/useAnalytics";
import { updateCheckResult } from "../lib/analyticsProps";
import ToggleSwitch from "../components/ToggleSwitch.vue";
import DownloadIcon from "../components/DownloadIcon.vue";
import TerminologyServerSelect from "../components/TerminologyServerSelect.vue";
import McpServerSettings from "../components/McpServerSettings.vue";
import { DEFAULT_MCP_PORT, isValidMcpPort } from "../lib/mcpConfig";

const TX_DOCS_URL = "https://openehr-explorer.dev/docs.html#terminology-servers";

const analytics = useAnalytics();
const route = useRoute();
const router = useRouter();

const settingsStore = useSettingsStore();
const updateStore = useUpdateStore();
const tourStore = useTourStore();
const whatsNewStore = useWhatsNewStore();

const form = ref<GlobalSettings>({
  version: 1,
  terminology_server_url: null,
  check_updates_on_startup: true,
  analytics_enabled: false,
  analytics_consent_asked: false,
  tours_enabled: true,
  tours_preference_asked: false,
  completed_tours: [],
  last_seen_version: null,
  last_launched_version: null,
  send_user_agent: true,
  snippet_attribution: true,
  heard_about_us_asked: false,
  mcp_enabled: false,
  mcp_port: 7399,
});
// Bumped after each save so the MCP section re-reads the live server status.
const mcpRefreshKey = ref(0);
const saving = ref(false);
const saveResult = ref<string | null>(null);
const showAnalyticsDetails = ref(false);
const saveError = ref<string | null>(null);
const configDir = ref<string | null>(null);
const toursResetMessage = ref<string | null>(null);
// The stored tours setting the form was last synced to, so Save can tell whether
// the user changed the toggle here or the startup question answered it meanwhile.
const toursEnabledBaseline = ref(true);

// The startup "show tours?" question can be answered while this page is open:
// follow the stored value so a later Save doesn't write the stale one back.
watch(
  () => settingsStore.settings.tours_enabled,
  (enabled) => {
    form.value.tours_enabled = enabled;
    toursEnabledBaseline.value = enabled;
  },
);

onMounted(async () => {
  await settingsStore.loadSettings();
  form.value = { ...settingsStore.settings };
  toursEnabledBaseline.value = settingsStore.settings.tours_enabled;
  // Load config directory path
  try {
    configDir.value = await invoke<string>("get_config_dir");
  } catch (e) {
    console.error("Failed to get config dir:", e);
  }
});

async function save() {
  saving.value = true;
  saveResult.value = null;
  saveError.value = null;
  if (!isValidMcpPort(form.value.mcp_port)) {
    if (form.value.mcp_enabled) {
      saveError.value = "The MCP server port must be between 1024 and 65535.";
      saving.value = false;
      return;
    }
    // The port field is hidden while the server is off; never send a value the
    // backend cannot parse.
    form.value.mcp_port = DEFAULT_MCP_PORT;
  }
  try {
    // Convert empty string to null
    const toSave = {
      ...form.value,
      terminology_server_url: form.value.terminology_server_url?.trim() || null,
      // Not editable here: keep the live value, or an earlier-mounted form would
      // write a stale "not asked yet" back after the referral question was answered.
      heard_about_us_asked: settingsStore.settings.heard_about_us_asked,
      // Same for the tours question; an explicit toggle here also counts as an answer.
      tours_preference_asked:
        settingsStore.settings.tours_preference_asked ||
        form.value.tours_enabled !== toursEnabledBaseline.value,
    };
    await settingsStore.saveSettings(toSave);
    mcpRefreshKey.value++;
    saveResult.value = "Settings saved successfully.";
    // Resulting state of the boolean settings (yes/no) — not which one
    // changed, and never the terminology URL itself.
    void analytics.track("settings_saved", {
      check_updates_on_startup: toSave.check_updates_on_startup ? "yes" : "no",
      tours_enabled: toSave.tours_enabled ? "yes" : "no",
      custom_terminology_server: toSave.terminology_server_url ? "yes" : "no",
      send_user_agent: toSave.send_user_agent ? "yes" : "no",
      snippet_attribution: toSave.snippet_attribution ? "yes" : "no",
      analytics_enabled: toSave.analytics_enabled ? "yes" : "no",
    });
  } catch (e) {
    saveError.value = String(e);
    void analytics.track("settings_save_failed");
  } finally {
    saving.value = false;
  }
}

function openTerminologyDocs() {
  void analytics.track("documentation_opened");
  void openUrl(TX_DOCS_URL);
}

async function openConfigDir() {
  if (configDir.value) {
    void analytics.track("settings_config_dir_opened");
    await revealItemInDir(configDir.value);
  }
}

const updatesSection = ref<HTMLElement | null>(null);

async function checkForUpdatesNow(source: "settings" | "palette" = "settings") {
  void analytics.track("update_check_triggered", { source });
  await updateStore.checkForUpdates();
  void analytics.track("update_check_completed", {
    source,
    result: updateCheckResult(updateStore.status),
  });
}

// Command palette hand-off ("Check for updates"): `?checkUpdates=1` runs the check once and
// the status line below the button shows the result. The param is dropped once consumed.
watch(
  () => route.query.checkUpdates,
  (flag) => {
    if (flag === undefined) return;
    const { checkUpdates: _consumed, ...rest } = route.query;
    void router.replace({ query: rest });
    // The Updates section is below the fold: bring it into view so the result is seen.
    void nextTick(() => updatesSection.value?.scrollIntoView({ block: "center" }));
    void checkForUpdatesNow("palette");
  },
  { immediate: true },
);

async function replayAllTours() {
  await tourStore.resetAllTours();
  // Only sync the field this action actually changed — overwriting the
  // whole form would silently discard any other edits the user hasn't
  // clicked "Save" on yet.
  form.value.completed_tours = [...settingsStore.settings.completed_tours];
  toursResetMessage.value = "Tours will be shown again as you visit each screen.";
  void analytics.track("tours_reset");
}

/** Manual replay for the app-wide intro tour — ignores completion state, like `replayAllTours`. */
function replayAppTour() {
  void analytics.track("tour_replayed", { tour_id: APP_INTRO_TOUR_ID });
  tourStore.start(APP_INTRO_TOUR_ID);
}

function viewWhatsNew() {
  whatsNewStore.showLatest();
  void analytics.track("whats_new_shown", {
    version: whatsNewStore.entries[0]?.version ?? "unknown",
    source: "manual",
  });
}

// Ctrl/Cmd+K quick actions for this page: jump to a section, or flip a setting
// and save it. Analytics consent is deliberately jump-only — it is changed by
// hand next to its explanation (ADR-0018).
const SETTINGS_SECTIONS = [
  { id: "terminology", label: "Terminology server", keywords: ["tx", "snomed", "loinc"] },
  { id: "updates", label: "Updates", keywords: ["version", "upgrade"] },
  { id: "network", label: "Network", keywords: ["user agent", "http"] },
  { id: "tours", label: "Product tours", keywords: ["tutorial", "onboarding"] },
  { id: "analytics", label: "Analytics", keywords: ["usage", "telemetry", "privacy", "consent"] },
] as const;

type ToggleKey =
  | "check_updates_on_startup"
  | "tours_enabled"
  | "send_user_agent"
  | "snippet_attribution";
const SETTINGS_TOGGLES: { key: ToggleKey; label: string; keywords: string[] }[] = [
  { key: "check_updates_on_startup", label: "Check for updates on startup", keywords: ["update"] },
  { key: "tours_enabled", label: "Product tours", keywords: ["tutorial", "onboarding"] },
  { key: "send_user_agent", label: "Send User-Agent to servers", keywords: ["header", "http"] },
  {
    key: "snippet_attribution",
    label: "Attribution in copied code",
    keywords: ["snippet", "comment"],
  },
];

usePaletteCommands(() => [
  ...SETTINGS_SECTIONS.map((section): PaletteCommand => ({
    id: `settings:jump-${section.id}`,
    label: `Settings: Go to ${section.label}`,
    keywords: ["section", "scroll", "settings", ...section.keywords],
    run: () =>
      document.getElementById(`settings-${section.id}`)?.scrollIntoView({ behavior: "smooth" }),
  })),
  ...SETTINGS_TOGGLES.map((toggle): PaletteCommand => ({
    id: `settings:toggle-${toggle.key}`,
    label: `Settings: ${settingsStore.settings[toggle.key] ? "Disable" : "Enable"} ${toggle.label}`,
    keywords: ["toggle", "switch", "settings", ...toggle.keywords],
    run: async () => {
      // Save only this setting, from what is stored, so unsaved edits in the form
      // (terminology URL, analytics consent) are not committed along with it.
      const next = !settingsStore.settings[toggle.key];
      try {
        await settingsStore.saveSettings({
          ...settingsStore.settings,
          [toggle.key]: next,
          // Switching tours on or off here is an answer to the startup question too.
          ...(toggle.key === "tours_enabled" ? { tours_preference_asked: true } : {}),
        });
        form.value[toggle.key] = next;
        saveError.value = null;
      } catch (e) {
        saveError.value = String(e);
      }
    },
  })),
]);
</script>

<template>
  <div class="settings-page">
    <div class="view-header">
      <h2>Global Settings</h2>
    </div>

    <div class="settings-form">
      <div id="settings-terminology" class="settings-section">
        <h3>Terminology</h3>
        <div class="section-divider"></div>

        <div class="form-group">
          <TerminologyServerSelect
            v-model="form.terminology_server_url"
            label="Default terminology server URL"
            placeholder="https://tx.fhir.ch/r4"
          />
          <p class="form-help">
            Resolves codes such as SNOMED CT and LOINC. Leave empty to turn this off.
            <a href="#" @click.prevent="openTerminologyDocs">Which server should I use?</a>
          </p>
        </div>
      </div>

      <div id="settings-network" class="settings-section">
        <h3>Network</h3>
        <div class="section-divider"></div>

        <div class="form-group">
          <div class="toggle-row">
            <ToggleSwitch
              v-model="form.send_user_agent"
              label="Identify openEHR Explorer to servers (User-Agent)"
            />
            <InfoTip
              label="About the User-Agent"
              text="Requests carry User-Agent: openehr-explorer/&lt;version&gt; so server operators can tell which client is connecting. Turn off to send none."
            />
          </div>
        </div>

        <div class="form-group">
          <div class="toggle-row">
            <ToggleSwitch
              v-model="form.snippet_attribution"
              label="Credit openEHR Explorer in copied code"
            />
            <InfoTip
              label="About the credit line"
              text="Adds one comment line to snippets copied from the Request Inspector."
            />
          </div>
        </div>
      </div>

      <McpServerSettings
        v-model:enabled="form.mcp_enabled"
        v-model:port="form.mcp_port"
        :refresh-key="mcpRefreshKey"
      />

      <div id="settings-updates" ref="updatesSection" class="settings-section">
        <h3>Updates</h3>
        <div class="section-divider"></div>

        <div class="form-group">
          <div class="toggle-row">
            <ToggleSwitch
              v-model="form.check_updates_on_startup"
              label="Check for updates on app startup"
            />
            <InfoTip
              label="About the update check"
              text="Checks GitHub Releases on launch and shows a notification if there is a new version. Only the app version and platform are sent."
            />
          </div>
        </div>

        <div class="form-group">
          <button
            type="button"
            class="btn btn-sm"
            @click="checkForUpdatesNow()"
            :disabled="updateStore.status === 'checking'"
          >
            <DownloadIcon />
            {{ updateStore.status === "checking" ? "Checking…" : "Check for Updates" }}
          </button>
          <p v-if="updateStore.status === 'up-to-date'" class="form-help update-status success">
            You're up to date &mdash; this is the latest version.
          </p>
          <p
            v-else-if="updateStore.status === 'available' && updateStore.update"
            class="form-help update-status success"
          >
            Update available: v{{ updateStore.update.version }} (current: v{{
              updateStore.update.currentVersion
            }}).
            {{
              updateStore.canSelfUpdate
                ? "See the banner above to download it."
                : "Update through your package manager, or reinstall the latest release."
            }}
          </p>
          <p v-else-if="updateStore.status === 'error'" class="form-help update-status error">
            Update check failed: {{ updateStore.error }}
          </p>
        </div>
      </div>

      <div id="settings-tours" class="settings-section">
        <h3>Product Tours</h3>
        <div class="section-divider"></div>

        <div class="form-group">
          <div class="toggle-row">
            <ToggleSwitch
              v-model="form.tours_enabled"
              label="Automatically show feature tours and What's New on updates"
            />
            <InfoTip
              label="About tours"
              text="Shows an app tour on first launch, a tour on your first visit to each screen and a summary after updates. The compass icon replays a tour even when this is off."
            />
          </div>
        </div>

        <div class="form-group tour-actions-group">
          <button type="button" class="btn btn-sm" @click="replayAppTour">Replay App Tour</button>
          <button type="button" class="btn btn-sm" @click="replayAllTours">Replay All Tours</button>
          <button type="button" class="btn btn-sm" @click="viewWhatsNew">View What's New</button>
        </div>
        <p v-if="toursResetMessage" class="form-help update-status success">
          {{ toursResetMessage }}
        </p>
      </div>

      <div id="settings-analytics" class="settings-section">
        <h3>Analytics</h3>
        <div class="section-divider"></div>

        <div class="form-group">
          <ToggleSwitch
            v-model="form.analytics_enabled"
            label="Help improve openEHR Explorer by sharing anonymous usage data"
          />
          <p class="form-help">
            Anonymous feature usage, sent to Aptabase. Never server URLs, credentials or patient
            data. One <em>session_started</em> ping is sent at each launch even when this is off.
          </p>
          <CollapsibleSection v-model:open="showAnalyticsDetails" title="What is collected">
            <p class="form-help">
              When enabled, openEHR Explorer sends coarse-grained, anonymous feature-usage events to
              <a href="https://aptabase.com" target="_blank" rel="noopener">Aptabase</a> (a
              privacy-first, GDPR-compliant analytics service). We collect: which features are used
              (e.g. <em>aql_executed</em>, <em>composition_viewed</em>), the CDR platform type
              (<em>ehrbase</em>/<em>better_platform</em>/<em>ferro_ehr</em>/<em>generic</em>), and
              standard system info that accompanies every event: app version, OS name and version,
              language, and webview engine version. If the app crashes or hits an unexpected error,
              we also receive the error type and the source file and line where it happened &mdash;
              never the error message itself.
            </p>
            <p class="form-help">
              We <strong>never</strong> collect server URLs, credentials, patient data, EHR IDs,
              composition content, query text, template content, or anything you type (the only
              exception is the one-time optional &ldquo;How did you hear about us?&rdquo; question,
              which you can skip). Your IP address reaches Aptabase's server with each request; per
              Aptabase's published policy it is not stored, and no cookies are used. Default is
              <strong>off</strong>.
            </p>
            <p class="form-help">
              <strong>One exception:</strong> regardless of this toggle, the app sends a single
              <em>session_started</em> ping once per launch so the project can count total sessions
              and see how many users opt in. Its only property is your consent choice (<em>yes</em>
              or <em>no</em>), with no feature usage; like every event it also carries the standard
              system info listed above and a random session ID. When you toggle this off,
              <strong>all other</strong> event collection stops immediately.
            </p>
          </CollapsibleSection>
        </div>
      </div>

      <div class="form-actions">
        <button class="btn btn-primary" @click="save" :disabled="saving">
          {{ saving ? "Saving..." : "Save" }}
        </button>
        <div v-if="saveResult" class="save-result success">{{ saveResult }}</div>
        <div v-if="saveError" class="save-result error">{{ saveError }}</div>
      </div>
    </div>

    <!-- Settings Files Info -->
    <div v-if="configDir" class="config-info">
      <h3>Settings Files</h3>
      <p class="config-hint">Application data is stored in the following files:</p>
      <ul class="config-file-list">
        <li><code>profiles.json</code> &mdash; Server profiles</li>
        <li><code>saved_queries.json</code> &mdash; Saved AQL queries</li>
        <li><code>settings.json</code> &mdash; Global settings</li>
      </ul>
      <p class="config-path">{{ configDir }}</p>
      <button class="btn btn-sm" @click="openConfigDir">Open Directory</button>
    </div>
  </div>
</template>

<style scoped>
.settings-page {
  padding: 24px;
  max-width: 700px;
}

.view-header {
  margin-bottom: 24px;
}
.view-header h2 {
  font-size: 20px;
  font-weight: 600;
}

.settings-form {
  padding: 20px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
}

.settings-section h3 {
  font-size: 15px;
  font-weight: 600;
  margin-bottom: 8px;
}

.toggle-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.section-divider {
  height: 1px;
  background: var(--color-border);
  margin-bottom: 16px;
}

.form-group {
  margin-bottom: 16px;
}
/* Exclude ToggleSwitch's root <label> — Vue scoped CSS also tags the root
   element of child components with the parent's scope attribute, so a bare
   `.form-group label` would otherwise hit the toggle and clobber its
   `display: inline-flex` with `display: block`, killing the gap between
   the switch and its text. */
.form-group label:not(.toggle) {
  display: block;
  font-size: 13px;
  font-weight: 600;
  color: var(--color-text-secondary);
  margin-bottom: 4px;
}
.form-group .input {
  width: 100%;
}
.form-help {
  margin-top: 4px;
  font-size: 12px;
  color: var(--color-text-muted);
  line-height: 1.4;
}
.form-help a {
  color: var(--color-primary);
  text-decoration: none;
}
.form-help a:hover {
  text-decoration: underline;
}
.update-status.success {
  color: var(--color-success);
}
.update-status.error {
  color: var(--color-error);
}

.tour-actions-group {
  display: flex;
  gap: 8px;
}

/* Stays in view while the page scrolls. */
.form-actions {
  position: sticky;
  bottom: 0;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  margin: 20px -20px -20px;
  padding: 12px 20px;
  background: var(--color-surface);
  border-top: 1px solid var(--color-border);
  border-radius: 0 0 var(--radius) var(--radius);
}

.save-result {
  padding: 8px 12px;
  border-radius: var(--radius);
  font-size: 13px;
}
.save-result.success {
  background: rgba(107, 255, 142, 0.1);
  color: var(--color-success);
  border: 1px solid var(--color-success);
}
.save-result.error {
  background: rgba(255, 107, 107, 0.1);
  color: var(--color-error);
  border: 1px solid var(--color-error);
}

.config-info {
  margin-top: 24px;
  padding: 20px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
}
.config-info h3 {
  font-size: 15px;
  font-weight: 600;
  margin-bottom: 8px;
}
.config-hint {
  font-size: 12px;
  color: var(--color-text-secondary);
  margin-bottom: 8px;
  line-height: 1.4;
}
.config-file-list {
  list-style: none;
  padding: 0;
  margin: 0 0 10px 0;
}
.config-file-list li {
  font-size: 12px;
  color: var(--color-text-secondary);
  line-height: 1.6;
}
.config-file-list code {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--color-text);
}
.config-path {
  font-size: 11px;
  font-family: var(--font-mono);
  color: var(--color-text-muted);
  word-break: break-all;
  margin-bottom: 10px;
  line-height: 1.4;
}
</style>
