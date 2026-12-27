<script setup lang="ts">
import ConfirmDialog from "../components/ConfirmDialog.vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { apiRoot, customApiPrefixLabel } from "../lib/apiPath";
import { ref, onMounted, watch, nextTick } from "vue";
import { useRoute, useRouter } from "vue-router";
import { useServerStore, type ServerProfile } from "../stores/server";
import SandboxPresets from "../components/SandboxPresets.vue";
import SplitButton from "../components/SplitButton.vue";
import {
  SANDBOX_PRESETS,
  presetProfile,
  profileMatchesPreset,
  type SandboxPreset,
  type SandboxPresetId,
} from "../lib/sandboxPresets";
import { useSandboxStarter, type SandboxVia } from "../composables/useSandboxStarter";
import { useAnalytics } from "../composables/useAnalytics";
import ServerFormDialog from "../components/ServerFormDialog.vue";
import TourReplayButton from "../components/TourReplayButton.vue";
import PlusIcon from "../components/PlusIcon.vue";
import EditButton from "../components/EditButton.vue";
import DeleteButton from "../components/DeleteButton.vue";
import LockIcon from "../components/LockIcon.vue";
import KeyIcon from "../components/KeyIcon.vue";
import ServerTypeBadge from "../components/ServerTypeBadge.vue";
import { AUTH_TYPE_LABELS } from "../lib/serverLabels";
import PlugIcon from "../components/PlugIcon.vue";
import CheckIcon from "../components/CheckIcon.vue";
import StarIcon from "../components/StarIcon.vue";

const serverStore = useServerStore();
const analytics = useAnalytics();

const cardTestLoading = ref<Record<string, boolean>>({});
const cardTestResult = ref<Record<string, { success: boolean; message: string }>>({});

const dialogOpen = ref(false);
const dialogProfile = ref<ServerProfile | null>(null);

onMounted(async () => {
  await serverStore.loadProfiles();
  for (const profile of serverStore.profiles) {
    const version = await serverStore.fetchServerVersion(profile.id);
    console.log(`Version for ${profile.name}:`, version);
  }
});

const router = useRouter();
const route = useRoute();
const { seedSandbox } = useSandboxStarter();
const dialogPreset = ref<SandboxPresetId | null>(null);
const dialogVia = ref<SandboxVia>("menu");
const presetBusy = ref<SandboxPresetId | null>(null);
const presetError = ref<string | null>(null);

// Presets without credentials connect in one click and open the AQL editor;
// the others open the form prefilled.
async function selectPreset(preset: SandboxPreset, via: SandboxVia) {
  presetError.value = null;
  if (preset.auth !== "none") {
    // A link confirmed while the form is already open must replace it: the
    // dialog only re-initialises when `open` flips, so close it first.
    if (dialogOpen.value) {
      dialogOpen.value = false;
      await nextTick();
    }
    newProfile();
    dialogPreset.value = preset.id;
    dialogVia.value = via;
    return;
  }
  presetBusy.value = preset.id;
  try {
    const profile = presetProfile(preset, crypto.randomUUID());
    await serverStore.saveProfile(profile);
    serverStore.setActiveServer(profile.id);
    void analytics.track("server_profile_created", {
      server_type: profile.server_type,
      auth_method: "none",
      has_api_path_prefix: "no",
    });
    await seedSandbox(profile.id, preset.id, via);
    await router.push("/aql");
  } catch (e) {
    presetError.value = `Could not set up ${preset.name}: ${String(e)}`;
  } finally {
    presetBusy.value = null;
  }
}

// `/servers?sandbox=<preset id>` comes from an `add-sandbox` deep link (OEH-181):
// run the same flow as clicking the preset, then drop the query. Runs on mount
// and on change, because a link confirmed while this view is already open only
// changes the query and does not mount it again.
let sandboxRequest = 0;
async function applySandboxQuery(id: unknown) {
  if (typeof id !== "string") return;
  const request = ++sandboxRequest;
  await router.replace({ path: route.path });
  const preset = SANDBOX_PRESETS.find((p) => p.id === id);
  if (!preset) return;
  await serverStore.loadProfiles();
  // A newer link arrived while profiles were loading: let it win.
  if (request !== sandboxRequest) return;
  const existing = serverStore.profiles.find((p) => profileMatchesPreset(p, preset));
  if (existing) {
    serverStore.setActiveServer(existing.id);
    return;
  }
  await selectPreset(preset, "link");
}

// Command palette hand-offs (Ctrl/Cmd+K): `?new=1` opens the add-server dialog and
// `?test=1` tests the active server on its card. Each is dropped once consumed.
async function applyPaletteQuery(query: typeof route.query) {
  const { new: wantsNew, test: wantsTest, ...rest } = query;
  if (wantsNew === undefined && wantsTest === undefined) return;
  await router.replace({ path: route.path, query: rest });
  if (wantsNew !== undefined) {
    // The dialog only re-initialises when `open` flips, so close an open one first.
    if (dialogOpen.value) {
      dialogOpen.value = false;
      await nextTick();
    }
    newProfile();
  }
  if (wantsTest !== undefined) {
    await serverStore.loadProfiles();
    const active = serverStore.profiles.find((p) => p.id === serverStore.activeServerId);
    if (active) await testProfileConnection(active);
  }
}

onMounted(() => applySandboxQuery(route.query.sandbox));
onMounted(() => applyPaletteQuery(route.query));
watch(
  () => route.query,
  (query) => void applyPaletteQuery(query),
);
watch(
  () => route.query.sandbox,
  (id) => void applySandboxQuery(id),
);

const presetMenuItems = SANDBOX_PRESETS.map((p) => ({
  id: p.id,
  label: p.name,
  description: p.auth === "none" ? "No account needed" : "Needs credentials",
}));

// The Add Server menu always opens the form prefilled, so nothing is saved
// until the user confirms.
function newProfileFromPreset(id: SandboxPresetId) {
  newProfile();
  dialogPreset.value = id;
  dialogVia.value = "menu";
}

function newProfile() {
  dialogPreset.value = null;
  dialogProfile.value = null;
  dialogOpen.value = true;
}

function editProfile(profile: ServerProfile) {
  dialogProfile.value = profile;
  dialogOpen.value = true;
}

function closeDialog() {
  dialogOpen.value = false;
  dialogProfile.value = null;
}

const profileToDelete = ref<ServerProfile | null>(null);

async function remove() {
  const id = profileToDelete.value?.id;
  profileToDelete.value = null;
  if (!id) return;
  await serverStore.deleteProfile(id);
  void analytics.track("server_profile_deleted");
}

async function toggleDefault(profile: ServerProfile) {
  await serverStore.setDefaultProfile(profile.id);
}

async function testProfileConnection(profile: ServerProfile) {
  cardTestLoading.value[profile.id] = true;
  delete cardTestResult.value[profile.id];
  try {
    const result = await serverStore.testConnection(profile.id);
    cardTestResult.value[profile.id] = { success: true, message: result };
  } catch (e) {
    cardTestResult.value[profile.id] = { success: false, message: String(e) };
  } finally {
    cardTestLoading.value[profile.id] = false;
  }
}

function isInsecureHttpUrl(url: string): boolean {
  try {
    const parsedUrl = new URL(url);
    if (parsedUrl.protocol !== "http:") {
      return false;
    }

    const isLocalhost =
      parsedUrl.hostname === "localhost" ||
      parsedUrl.hostname === "127.0.0.1" ||
      parsedUrl.hostname === "::1" ||
      parsedUrl.hostname.startsWith("192.168.") ||
      parsedUrl.hostname.startsWith("10.") ||
      parsedUrl.hostname.match(/^172\.(1[6-9]|2[0-9]|3[0-1])\./);

    return !isLocalhost;
  } catch {
    return false;
  }
}

/**
 * Tooltip text for a card's Use/Active and Set as Default buttons.
 * Both are toggles whose label only states the *current* state ("Active",
 * "Default"), so the hint spells out what a click would do — or, for the
 * already-active server, why the button is disabled. Tooltip only, no
 * `aria-label`: these buttons already have a visible text label, and
 * overriding it with different wording breaks voice control ("click Set as
 * Default") — unlike the icon-only Edit/Delete buttons, which have no
 * visible name to preserve.
 */
function activeTooltip(profile: ServerProfile): string {
  return profile.id === serverStore.activeServerId
    ? "This is the server the app is currently using"
    : "Switch the app to this server";
}

function defaultTooltip(profile: ServerProfile): string {
  return profile.is_default
    ? "Preselected on app start — click to stop preselecting it"
    : "Preselect this server on app start";
}

/**
 * Clicking anywhere on a card selects that server (makes it active), except on interactive
 * controls (buttons, links) which keep their own behavior, or while the user
 * is selecting text. The Use button stays for keyboard/screen-reader users.
 */
function onCardClick(event: MouseEvent, profile: ServerProfile) {
  if (profile.id === serverStore.activeServerId) return;
  const target = event.target as HTMLElement | null;
  // The URL and a test-result message are selectable text (to copy them), so
  // clicks on them never select the server — that avoids switching servers on a
  // double-click selection, whatever the platform's double-click interval.
  // The name and badges are not selectable.
  if (target?.closest("button, a, input, select, textarea, .profile-url, .card-test-message")) {
    return;
  }
  if (window.getSelection()?.toString()) return;
  serverStore.setActiveServer(profile.id);
}

/** Tooltip for the auth badge: how requests to this server authenticate. */
function authTooltip(profile: ServerProfile): string {
  const auth = profile.auth_method;
  switch (auth.type) {
    case "basic":
      return `HTTP Basic authentication as "${auth.username}"`;
    case "bearer":
      return "Bearer token authentication (Authorization header)";
    default:
      return "No authentication — requests are sent without credentials";
  }
}

function credentialBackendLabel(backend: string): string {
  switch (backend) {
    case "os_keychain":
      return "OS Keychain";
    case "encrypted_file":
      return "Encrypted File";
    default:
      return backend;
  }
}

const SANDBOX_DOCS_URL = "https://openehr-explorer.dev/docs.html#sandbox";

// Opens the "Setting Up a Sandbox" docs section in the system browser.
async function openSandboxDocs() {
  try {
    await openUrl(SANDBOX_DOCS_URL);
  } catch (e) {
    console.error("Could not open sandbox docs:", e);
  }
}

// Opens a profile's full API root (base URL + prefix) in the system browser.
async function openApiRoot(profile: ServerProfile) {
  try {
    await openUrl(apiRoot(profile.base_url, profile.api_path_prefix));
  } catch (e) {
    cardTestResult.value[profile.id] = { success: false, message: `Could not open browser: ${e}` };
  }
}
</script>

<template>
  <div class="server-manager">
    <div class="view-header">
      <h2>Server Profiles</h2>
      <div class="header-actions">
        <TourReplayButton tour-id="servers" view-label="Server Manager" />
        <SplitButton
          :items="presetMenuItems"
          menu-label="Add a sandbox server"
          tour-id="server-add"
          @primary="newProfile"
          @select="(id) => newProfileFromPreset(id as SandboxPresetId)"
        >
          <PlusIcon />
          Add Server
        </SplitButton>
      </div>
    </div>

    <div class="content-area">
      <!-- Profile list -->
      <div class="profile-list">
        <div
          v-for="profile in serverStore.profiles"
          :key="profile.id"
          class="profile-card"
          :class="{
            active: profile.id === serverStore.activeServerId,
            clickable: profile.id !== serverStore.activeServerId,
          }"
          @click="onCardClick($event, profile)"
          @keydown.enter.self="serverStore.setActiveServer(profile.id)"
        >
          <div class="profile-info">
            <div class="profile-name">{{ profile.name }}</div>
            <div class="profile-url">{{ profile.base_url }}</div>
            <div class="profile-meta">
              <ServerTypeBadge :server-type="profile.server_type" />
              <span class="badge auth-badge" :data-tooltip="authTooltip(profile)">
                <KeyIcon />
                {{ AUTH_TYPE_LABELS[profile.auth_method.type] }}
              </span>
              <a
                v-if="customApiPrefixLabel(profile.api_path_prefix)"
                class="badge prefix-badge"
                :href="apiRoot(profile.base_url, profile.api_path_prefix)"
                :data-tooltip="`Custom API path prefix — opens ${apiRoot(profile.base_url, profile.api_path_prefix)} in your browser`"
                @click.prevent="openApiRoot(profile)"
              >
                {{ customApiPrefixLabel(profile.api_path_prefix) }}
              </a>
              <span
                v-if="serverStore.versionInfo[profile.id]?.server_version"
                class="badge version-badge"
                :data-tooltip="`Server version ${serverStore.versionInfo[profile.id]?.server_version ?? ''}`"
              >
                v{{ serverStore.versionInfo[profile.id]?.server_version }}
              </span>
              <span
                v-if="isInsecureHttpUrl(profile.base_url)"
                class="badge warning-badge"
                data-tooltip="Using HTTP for a remote server (credentials sent unencrypted)"
              >
                ⚠️ HTTP
              </span>
              <output
                v-if="profile.credentials_unavailable"
                class="badge warning-badge"
                data-tooltip="The saved password/token could not be read from the credential store (keychain access denied or cancelled?). Allow access when prompted, or edit the server and re-enter it."
              >
                Credentials unavailable
              </output>
              <span
                class="badge secure-badge"
                :data-tooltip="`Credentials stored via ${credentialBackendLabel(profile.credential_backend)}`"
              >
                <LockIcon />
                {{ credentialBackendLabel(profile.credential_backend) }}
              </span>
            </div>
            <div
              v-if="cardTestResult[profile.id]"
              class="card-test-result"
              :class="cardTestResult[profile.id].success ? 'success' : 'error'"
            >
              <span class="card-test-message">{{ cardTestResult[profile.id].message }}</span>
              <button
                type="button"
                class="card-test-dismiss"
                aria-label="Dismiss test result"
                @click="delete cardTestResult[profile.id]"
              >
                <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
                  <path
                    d="M2 2l8 8M10 2l-8 8"
                    stroke="currentColor"
                    stroke-width="1.5"
                    stroke-linecap="round"
                    fill="none"
                  />
                </svg>
              </button>
            </div>
          </div>
          <div class="profile-actions">
            <button
              class="btn btn-sm"
              data-tooltip="Test the connection to this server"
              @click="testProfileConnection(profile)"
              :disabled="cardTestLoading[profile.id]"
            >
              <PlugIcon />
              {{ cardTestLoading[profile.id] ? "Testing..." : "Test" }}
            </button>
            <button
              class="btn btn-sm"
              :class="{ 'btn-active-state': profile.id === serverStore.activeServerId }"
              :data-tooltip="activeTooltip(profile)"
              :disabled="profile.id === serverStore.activeServerId"
              @click="serverStore.setActiveServer(profile.id)"
            >
              <CheckIcon v-if="profile.id === serverStore.activeServerId" />
              {{ profile.id === serverStore.activeServerId ? "Active" : "Use" }}
            </button>
            <button
              type="button"
              class="btn btn-sm"
              :class="{ 'btn-active-toggle': profile.is_default }"
              :data-tooltip="defaultTooltip(profile)"
              @click="toggleDefault(profile)"
            >
              <StarIcon :filled="profile.is_default" />
              {{ profile.is_default ? "Default" : "Set as Default" }}
            </button>
            <EditButton
              title="Edit server profile"
              variant="bordered"
              size="md"
              @click="editProfile(profile)"
            />
            <DeleteButton
              title="Delete server profile"
              variant="bordered"
              size="md"
              @click="profileToDelete = profile"
            />
          </div>
        </div>

        <div v-if="serverStore.profiles.length === 0" class="empty-state">
          <h3>No servers configured</h3>
          <p>Add a server profile to connect to an openEHR CDR.</p>
          <p>
            No CDR of your own yet? Start with a sandbox below, or see{{ " " }}
            <a :href="SANDBOX_DOCS_URL" @click.prevent="openSandboxDocs">Setting Up a Sandbox</a>.
          </p>
          <p v-if="presetError" class="error-msg" role="alert">{{ presetError }}</p>
          <SandboxPresets
            :busy="presetBusy"
            @select="(preset) => selectPreset(preset, 'welcome')"
          />
        </div>
      </div>
    </div>

    <ServerFormDialog
      :open="dialogOpen"
      :profile="dialogProfile"
      :preset="dialogPreset"
      :preset-via="dialogVia"
      @close="closeDialog"
    />

    <ConfirmDialog
      v-if="profileToDelete"
      title="Delete server profile?"
      confirm-label="Delete profile"
      id-prefix="delete-server"
      @confirm="remove"
      @cancel="profileToDelete = null"
    >
      <strong>{{ profileToDelete.name }}</strong> and its saved credentials will be removed from
      this computer. Data on the server isn't affected.
    </ConfirmDialog>
  </div>
</template>

<style scoped>
.server-manager {
  padding: 24px;
  max-width: 900px;
}

.view-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 24px;
}
.view-header .header-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
.view-header h2 {
  font-size: 20px;
  font-weight: 600;
}

.content-area {
  display: flex;
  gap: 24px;
}

.profile-list {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.profile-card {
  padding: 16px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.profile-card.active {
  border-color: var(--color-primary-dim);
}
.profile-card.clickable {
  cursor: pointer;
}
.profile-card.clickable:hover {
  border-color: var(--color-primary);
}

.profile-name {
  user-select: none;
  font-weight: 600;
  margin-bottom: 4px;
}
.profile-url {
  font-size: 12px;
  color: var(--color-text-secondary);
  font-family: var(--font-mono);
  margin-bottom: 6px;
}
.profile-meta {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}
/* Badges are labels, not text to select or click: arrow cursor, no selection.
   The prefix badge is the one link, and keeps its pointer. */
.profile-meta .badge {
  user-select: none;
  cursor: default;
}
.profile-meta .prefix-badge {
  cursor: pointer;
}
.prefix-badge {
  font-family: var(--font-mono);
  text-decoration: none;
}
.prefix-badge:hover,
.prefix-badge:focus-visible {
  border-color: var(--color-primary);
  color: var(--color-primary);
}
.auth-badge {
  gap: 5px;
}
.version-badge {
  background: var(--color-primary-dim);
  color: #fff;
  font-weight: 600;
}
.btn-active-toggle {
  border-color: #eab308;
  color: #eab308;
}
.btn-active-toggle:hover {
  background: #eab308;
  color: var(--color-bg);
}
.btn-active-state:disabled {
  border-color: var(--color-primary);
  color: var(--color-primary);
  background: var(--color-primary-dim);
  font-weight: 600;
  cursor: default;
  opacity: 1;
}
.warning-badge {
  background: rgba(255, 193, 7, 0.15);
  color: #f59e0b;
  font-weight: 600;
  border: 1px solid #fbbf24;
}
.secure-badge {
  /* The icon is a real element now, not a glyph inside the label text, so
     the badge needs to space it from the label itself. */
  gap: 5px;
  background: rgba(34, 197, 94, 0.1);
  color: #22c55e;
  font-weight: 600;
  border: 1px solid rgba(34, 197, 94, 0.3);
}
/* Mirrors `.test-result` in ServerFormDialog.vue so the card and the dialog
   present connection-test outcomes identically. */
.card-test-result {
  margin-top: 12px;
  padding: 8px 12px;
  border-radius: var(--radius);
  font-size: 13px;
  line-height: 1.4;
  display: flex;
  align-items: flex-start;
  gap: 8px;
}
.card-test-message {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
.card-test-dismiss {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  padding: 0;
  margin: 0 -4px 0 0;
  background: transparent;
  border: none;
  border-radius: var(--radius);
  color: inherit;
  cursor: pointer;
}
.card-test-dismiss:hover {
  background: rgba(255, 255, 255, 0.1);
}
.card-test-result.success {
  background: rgba(107, 255, 142, 0.1);
  color: var(--color-success);
  border: 1px solid var(--color-success);
}
.card-test-result.error {
  background: rgba(255, 107, 107, 0.1);
  color: var(--color-error);
  border: 1px solid var(--color-error);
}
.profile-actions {
  display: flex;
  /* Without this the row stretches every button to the height of its tallest
     item — the 26px icon buttons — which silently inflated the compact
     `.btn-sm` text buttons (Test / Use / Set as Default) well past their own
     padding. Center instead so each keeps its intended size. */
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.empty-state {
  padding: 40px 20px;
  text-align: center;
  color: var(--color-text-secondary);
}
.empty-state h3 {
  margin-bottom: 8px;
}
.empty-state a {
  color: var(--color-primary);
  text-decoration: none;
}
.empty-state a:hover {
  text-decoration: underline;
}
</style>
