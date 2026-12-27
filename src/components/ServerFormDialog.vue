<script setup lang="ts">
import { ref, computed, watch, nextTick } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  useServerStore,
  type DetectedServerType,
  type ServerProfile,
  type ServerProfileInput,
} from "../stores/server";
import { useSettingsStore } from "../stores/settings";
import { useAnalytics } from "../composables/useAnalytics";
import { classifyConnectionError } from "../lib/analyticsProps";
import { AUTH_TYPE_LABELS, SERVER_TYPE_LABELS } from "../lib/serverLabels";
import SearchableSelect, { type SearchableSelectOption } from "./SearchableSelect.vue";
import LockIcon from "./LockIcon.vue";
import SparkleIcon from "./SparkleIcon.vue";
import CollapsibleSection from "./CollapsibleSection.vue";
import CopyButton from "./CopyButton.vue";
import TerminologyServerSelect from "./TerminologyServerSelect.vue";
import { presetProfile, SANDBOX_PRESETS, type SandboxPresetId } from "../lib/sandboxPresets";
import { useSandboxStarter, type SandboxVia } from "../composables/useSandboxStarter";
import { apiRoot, customApiPrefixLabel, DEFAULT_API_PATH_PREFIX } from "../lib/apiPath";
import { useEscapeKey } from "../composables/useEscapeKey";
import { useFocusTrap } from "../composables/useFocusTrap";

const props = defineProps<{
  open: boolean;
  profile: ServerProfile | null;
  /** Sandbox preset to prefill a new profile with. */
  preset?: SandboxPresetId | null;
  /** How the preset was picked, for the usage count. */
  presetVia?: SandboxVia;
}>();

const emit = defineEmits<{
  close: [];
  saved: [];
}>();

const serverStore = useServerStore();
const settingsStore = useSettingsStore();
const analytics = useAnalytics();
const { seedSandbox } = useSandboxStarter();

const selectedPreset = ref<SandboxPresetId | "">("");
const presetInfo = computed(() => SANDBOX_PRESETS.find((p) => p.id === selectedPreset.value));

function applyPreset(id: SandboxPresetId | "") {
  selectedPreset.value = id;
  const preset = SANDBOX_PRESETS.find((p) => p.id === id);
  if (!preset) return;
  form.value = presetProfile(preset, form.value.id);
  testResult.value = null;
  testError.value = null;
  validateBaseUrl(preset.base_url);
}

const globalTerminologyUrl = computed(() => settingsStore.settings.terminology_server_url || "");

// Blank input means "use the default prefix" (null), which is distinct from an
// explicit "/" (the base URL already is the API root).
const apiPathPrefixInput = computed({
  // A saved empty string means "no prefix"; show it as "/" so it isn't mistaken
  // for the blank default-prefix state (and silently reset on the next save).
  get: () => (form.value.api_path_prefix === "" ? "/" : (form.value.api_path_prefix ?? "")),
  set: (value: string) => {
    form.value.api_path_prefix = value.trim() === "" ? null : value;
  },
});

const apiRootPreview = computed(() =>
  apiRoot(form.value.base_url || "http://localhost:8080", form.value.api_path_prefix),
);

// Advanced settings always start collapsed (a custom prefix is also shown as a
// badge on the profile's card, so it isn't hidden from view).
const showAdvanced = ref(false);

// Current prefix, shown on the collapsed "Advanced settings" row.
const apiPrefixSummary = computed(
  () => customApiPrefixLabel(form.value.api_path_prefix) ?? `${DEFAULT_API_PATH_PREFIX} (default)`,
);

const editingExistingId = ref<string | null>(null);
const testResult = ref<string | null>(null);
const testError = ref<string | null>(null);
// Folder the app tried to save into; set only after a failed save so the user
// can create it by hand (e.g. Store/locked-down Windows installs).
const saveFailureDir = ref<string | null>(null);
// Bumped whenever the form is (re)initialised so a late folder lookup from an
// earlier session can't resurrect the hint on a fresh form.
let formSession = 0;
const urlValidationError = ref<string | null>(null);
const urlValidationWarning = ref<string | null>(null);
const saving = ref(false);

type ServerTypeValue = ServerProfileInput["server_type"];
/** Form state: `server_type` is "" until the user picks one or auto-detects it. */
type ServerFormState = Omit<ServerProfileInput, "server_type"> & {
  server_type: ServerTypeValue | "";
};

const serverTypeError = ref<string | null>(null);

const form = ref<ServerFormState>({
  id: "",
  name: "",
  base_url: "",
  server_type: "",
  auth_method: { type: "none" },
});

// Typed accessors for the discriminated auth_method/admin_auth_method unions,
// so the template can v-model into the active variant's fields without `any` casts.
const basicUsername = computed({
  get: () => (form.value.auth_method.type === "basic" ? form.value.auth_method.username : ""),
  set: (value: string) => {
    if (form.value.auth_method.type === "basic") form.value.auth_method.username = value;
  },
});

const basicPassword = computed({
  get: () => (form.value.auth_method.type === "basic" ? form.value.auth_method.password : ""),
  set: (value: string) => {
    if (form.value.auth_method.type === "basic") form.value.auth_method.password = value;
  },
});

const bearerToken = computed({
  get: () => (form.value.auth_method.type === "bearer" ? form.value.auth_method.token : ""),
  set: (value: string) => {
    if (form.value.auth_method.type === "bearer") form.value.auth_method.token = value;
  },
});

const adminBasicUsername = computed({
  get: () =>
    form.value.admin_auth_method?.type === "basic" ? form.value.admin_auth_method.username : "",
  set: (value: string) => {
    if (form.value.admin_auth_method?.type === "basic") {
      form.value.admin_auth_method.username = value;
    }
  },
});

const adminBasicPassword = computed({
  get: () =>
    form.value.admin_auth_method?.type === "basic" ? form.value.admin_auth_method.password : "",
  set: (value: string) => {
    if (form.value.admin_auth_method?.type === "basic") {
      form.value.admin_auth_method.password = value;
    }
  },
});

const adminBearerToken = computed({
  get: () =>
    form.value.admin_auth_method?.type === "bearer" ? form.value.admin_auth_method.token : "",
  set: (value: string) => {
    if (form.value.admin_auth_method?.type === "bearer") {
      form.value.admin_auth_method.token = value;
    }
  },
});

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      if (props.profile) {
        initEditForm(props.profile);
      } else {
        initNewForm();
        applyPreset(props.preset ?? "");
      }
    }
  },
);

function initNewForm() {
  formSession++;
  form.value = {
    id: crypto.randomUUID(),
    name: "",
    base_url: "http://localhost:8080/ehrbase",
    server_type: "",
    auth_method: { type: "basic", username: "", password: "" },
    terminology_url: null,
    api_path_prefix: null,
  };
  editingExistingId.value = null;
  selectedPreset.value = "";
  showAdvanced.value = false;
  testResult.value = null;
  testError.value = null;
  saveFailureDir.value = null;
  urlValidationError.value = null;
  urlValidationWarning.value = null;
}

function initEditForm(profile: ServerProfile) {
  formSession++;
  // Convert public profile to input form. Secret fields are empty
  // (user must re-enter them to change; otherwise backend keeps existing secrets).
  form.value = {
    id: profile.id,
    name: profile.name,
    base_url: profile.base_url,
    server_type: profile.server_type,
    auth_method: publicAuthToInput(profile.auth_method),
    admin_auth_method: profile.admin_auth_method
      ? publicAuthToInput(profile.admin_auth_method)
      : null,
    terminology_url: profile.terminology_url || null,
    api_path_prefix: profile.api_path_prefix ?? null,
  };
  editingExistingId.value = profile.id;
  selectedPreset.value = "";
  showAdvanced.value = false;
  testResult.value = null;
  testError.value = null;
  saveFailureDir.value = null;
  urlValidationError.value = null;
  urlValidationWarning.value = null;
  validateBaseUrl(profile.base_url);
}

/** Convert a public auth (no secrets) to an input auth (with empty secret fields). */
function publicAuthToInput(
  auth:
    | { type: "none" }
    | { type: "basic"; username: string; has_password: boolean }
    | { type: "bearer"; has_token: boolean },
): ServerProfileInput["auth_method"] {
  switch (auth.type) {
    case "none":
      return { type: "none" };
    case "basic":
      return { type: "basic", username: auth.username, password: "" };
    case "bearer":
      return { type: "bearer", token: "" };
  }
}

function validateBaseUrl(url: string): boolean {
  urlValidationError.value = null;
  urlValidationWarning.value = null;

  if (!url || url.trim() === "") {
    urlValidationError.value = "Base URL is required";
    return false;
  }

  let parsedUrl: URL;
  try {
    parsedUrl = new URL(url);
  } catch {
    urlValidationError.value = "Invalid URL format";
    return false;
  }

  const dangerousSchemes = ["javascript", "data", "file", "vbscript", "about"];
  if (dangerousSchemes.includes(parsedUrl.protocol.replace(":", ""))) {
    urlValidationError.value = `Dangerous URL scheme '${parsedUrl.protocol}' is not allowed`;
    return false;
  }

  if (parsedUrl.protocol !== "http:" && parsedUrl.protocol !== "https:") {
    urlValidationError.value = "URL must use http:// or https:// protocol";
    return false;
  }

  if (parsedUrl.protocol === "http:") {
    const isLocalhost =
      parsedUrl.hostname === "localhost" ||
      parsedUrl.hostname === "127.0.0.1" ||
      parsedUrl.hostname === "::1" ||
      parsedUrl.hostname.startsWith("192.168.") ||
      parsedUrl.hostname.startsWith("10.") ||
      /^172\.(1[6-9]|2\d|3[0-1])\./.test(parsedUrl.hostname);

    if (!isLocalhost) {
      urlValidationWarning.value =
        "Using HTTP for a remote server will send credentials unencrypted. Consider using HTTPS.";
    }
  }

  return true;
}

async function revealError(selector: string) {
  await nextTick();
  const message = dialogOverlayEl.value?.querySelector(selector);
  // The whole field, so the input comes into view along with its message.
  (message?.closest(".form-group") ?? message)?.scrollIntoView({ block: "nearest" });
}

async function save() {
  if (!validateBaseUrl(form.value.base_url)) {
    void revealError(".validation-message.error");
    return;
  }
  const serverType = form.value.server_type;
  if (!serverType) {
    serverTypeError.value = "Select a server type, or use Auto-detect.";
    void revealError('[data-testid="server-type-error"]');
    return;
  }
  // Snapshot before save — editingExistingId is null when creating a brand
  // new profile, so we use it to distinguish created-vs-updated. Updates are
  // deliberately NOT tracked to keep event volume down; only the initial
  // create is recorded.
  const wasCreating = editingExistingId.value === null;
  // Profile shape (enums only): auth type and whether a custom API path prefix
  // is set — a hint at non-standard CDR deployments. Never the prefix itself.
  const profileProps = {
    server_type: serverType,
    auth_method: form.value.auth_method.type,
    has_api_path_prefix: form.value.api_path_prefix?.trim() ? "yes" : "no",
  };
  testResult.value = null;
  testError.value = null;
  saveFailureDir.value = null;
  const session = formSession;
  saving.value = true;
  try {
    const preset = presetInfo.value?.id;
    await serverStore.saveProfile({ ...form.value, server_type: serverType });
    if (wasCreating) {
      if (preset) await seedSandbox(form.value.id, preset, props.presetVia ?? "menu");
      // Platform-distribution signal — server_type is a known enum so it's
      // safe to include. Never URL, name, or auth material.
      void analytics.track("server_profile_created", profileProps);
    } else {
      void analytics.track("server_profile_updated", profileProps);
    }
    emit("saved");
    handleClose();
  } catch (e) {
    testError.value = `Save failed: ${String(e)}`;
    // Only the numeric OS error code is reported, never the message (it holds paths).
    const osError = Number(/os error (\d+)/i.exec(String(e))?.[1] ?? 0);
    void analytics.track("storage_error", { operation: "save_server_profile", os_error: osError });
    // Folder advice only fits directory/write failures, not e.g. an encryption-key
    // mismatch (which needs an app restart; creating a folder can't help).
    if (/cannot (create config dir|write) /.test(String(e))) {
      const dir = await invoke<string>("get_config_dir").catch(() => null);
      if (session === formSession) saveFailureDir.value = dir;
    }
  } finally {
    saving.value = false;
  }
}

async function testConnection() {
  testResult.value = null;
  testError.value = null;
  try {
    // For unsaved profiles (or profiles being edited), use unsaved connection test
    testResult.value = await serverStore.testUnsavedConnection(inputForProbe());
    void analytics.track("server_connection_tested", {
      server_type: form.value.server_type || "unselected",
      auth_method: form.value.auth_method.type,
      outcome: "success",
    });
  } catch (e) {
    testError.value = String(e);
    void analytics.track("server_connection_tested", {
      server_type: form.value.server_type || "unselected",
      auth_method: form.value.auth_method.type,
      outcome: "error",
      reason: classifyConnectionError(e),
    });
  }
}

/**
 * Option lists for the form's three dropdowns. They're short and fixed, so
 * the point of SearchableSelect here isn't filtering — it's that a native
 * `<select>` renders the platform's own control (light popup, system font,
 * OS-drawn chevron) in the middle of the app's dark chrome, and looks
 * foreign next to the `.input` fields above and below it.
 */
const SERVER_TYPE_OPTIONS: SearchableSelectOption[] = Object.entries(SERVER_TYPE_LABELS).map(
  ([value, label]) => ({ value, label }),
);

const AUTH_TYPE_OPTIONS: SearchableSelectOption[] = [
  { value: "none", label: "None" },
  { value: "basic", label: AUTH_TYPE_LABELS.basic! },
  { value: "bearer", label: AUTH_TYPE_LABELS.bearer! },
];

const ADMIN_AUTH_TYPE_OPTIONS: SearchableSelectOption[] = [
  { value: "none_admin", label: "Same as above" },
  { value: "basic", label: "Basic Auth" },
  { value: "bearer", label: "Bearer Token" },
];

/** Connection test and detection don't depend on the type; "generic" fills the required field. */
function inputForProbe(): ServerProfileInput {
  return { ...form.value, server_type: form.value.server_type || "generic" };
}

function setServerType(type: string | null) {
  if (type) {
    form.value.server_type = type as ServerTypeValue;
    serverTypeError.value = null;
  }
  // A deliberate choice supersedes whatever auto-detection last said.
  detection.value = null;
  detectionError.value = null;
}

const detecting = ref(false);
const detection = ref<DetectedServerType | null>(null);
const detectionError = ref<string | null>(null);

const detectedTypeLabel = computed(
  () =>
    SERVER_TYPE_OPTIONS.find((o) => o.value === detection.value?.server_type)?.label ??
    detection.value?.server_type ??
    "",
);

const detectedSummary = computed(() =>
  [detectedTypeLabel.value, detection.value?.version].filter(Boolean).join(" "),
);

/** Probe the server (see ADR-0036) and fill in the Server Type field. */
async function detectType() {
  if (detecting.value || !form.value.base_url.trim()) return;
  const session = formSession;
  // Keep the previous result on screen while probing and swap it once the new
  // one arrives; clearing it up front makes the dialog jump in height.
  detecting.value = true;
  try {
    const result = await serverStore.detectServerType(inputForProbe());
    if (session !== formSession) return;
    form.value.server_type = result.server_type;
    serverTypeError.value = null;
    detectionError.value = null;
    detection.value = result;
    void analytics.track("server_type_detected", {
      server_type: result.server_type,
      confidence: result.confidence,
    });
  } catch (e) {
    if (session === formSession) {
      detection.value = null;
      detectionError.value = String(e).replace(/^Error: /, "");
    }
  } finally {
    detecting.value = false;
  }
}

function setAuthType(type: string) {
  if (type === "none") {
    form.value.auth_method = { type: "none" };
  } else if (type === "basic") {
    form.value.auth_method = { type: "basic", username: "", password: "" };
  } else if (type === "bearer") {
    form.value.auth_method = { type: "bearer", token: "" };
  }
}

// Server types with admin API routes this app uses (EHR/template deletion, template overwrite).
const supportsAdminCredentials = computed(() =>
  ["ehrbase", "ferro_ehr", "better_platform"].includes(form.value.server_type),
);
const adminCredentialsLabel = computed(() => {
  switch (form.value.server_type) {
    case "ehrbase":
      return "Admin Credentials (for EHR deletion, template overwrite and deletion)";
    case "better_platform":
      return "Admin Credentials (for template deletion)";
    default:
      return "Admin Credentials (for EHR and template deletion)";
  }
});

function setAdminAuthType(type: string) {
  if (type === "none_admin") {
    form.value.admin_auth_method = null;
  } else if (type === "basic") {
    form.value.admin_auth_method = { type: "basic", username: "", password: "" };
  } else if (type === "bearer") {
    form.value.admin_auth_method = { type: "bearer", token: "" };
  }
}

/** Check if we are editing a profile that already has a saved secret for a field. */
function existingProfileHasPassword(): boolean {
  if (!editingExistingId.value) return false;
  const existing = serverStore.profiles.find((p) => p.id === editingExistingId.value);
  if (!existing) return false;
  return existing.auth_method.type === "basic" && existing.auth_method.has_password;
}

function existingProfileHasToken(): boolean {
  if (!editingExistingId.value) return false;
  const existing = serverStore.profiles.find((p) => p.id === editingExistingId.value);
  if (!existing) return false;
  return existing.auth_method.type === "bearer" && existing.auth_method.has_token;
}

function existingProfileHasAdminPassword(): boolean {
  if (!editingExistingId.value) return false;
  const existing = serverStore.profiles.find((p) => p.id === editingExistingId.value);
  if (!existing?.admin_auth_method) return false;
  return existing.admin_auth_method.type === "basic" && existing.admin_auth_method.has_password;
}

function existingProfileHasAdminToken(): boolean {
  if (!editingExistingId.value) return false;
  const existing = serverStore.profiles.find((p) => p.id === editingExistingId.value);
  if (!existing?.admin_auth_method) return false;
  return existing.admin_auth_method.type === "bearer" && existing.admin_auth_method.has_token;
}

function handleClose() {
  testResult.value = null;
  testError.value = null;
  emit("close");
}

useEscapeKey(() => props.open, handleClose);
const dialogOverlayEl = ref<HTMLElement | null>(null);
useFocusTrap(dialogOverlayEl);
</script>

<template>
  <div
    v-if="open"
    ref="dialogOverlayEl"
    class="dialog-overlay"
    @click.self="handleClose"
    @keydown.esc.prevent="handleClose"
  >
    <dialog open class="dialog" aria-modal="true" aria-labelledby="server-form-title">
      <div class="dialog-header">
        <h2 id="server-form-title">{{ editingExistingId ? "Edit" : "Add" }} Server Profile</h2>
        <button type="button" class="close-btn" aria-label="Close" @click="handleClose">×</button>
      </div>

      <div class="dialog-body">
        <form @submit.prevent="save">
          <div v-if="presetInfo" class="preset-info" role="note">
            <svg
              class="preset-info-icon"
              width="20"
              height="20"
              viewBox="0 0 20 20"
              fill="none"
              xmlns="http://www.w3.org/2000/svg"
              aria-hidden="true"
            >
              <circle cx="10" cy="10" r="8" stroke="currentColor" stroke-width="1.5" />
              <path d="M10 10V14" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
              <circle cx="10" cy="7" r="0.75" fill="currentColor" />
            </svg>
            <p>
              {{ presetInfo.description }} {{ presetInfo.credentialsHint }}{{ " " }}
              <a :href="presetInfo.helpUrl" @click.prevent="openUrl(presetInfo.helpUrl)">Details</a>
            </p>
          </div>

          <div class="form-group">
            <label for="server-name">Name</label>
            <input id="server-name" class="input" v-model="form.name" placeholder="My EHRBase" />
          </div>

          <div class="form-group">
            <label for="server-base-url">Base URL</label>
            <input
              id="server-base-url"
              class="input"
              v-model="form.base_url"
              placeholder="http://localhost:8080/ehrbase"
              @input="validateBaseUrl(form.base_url)"
              :class="{ 'input-error': urlValidationError, 'input-warning': urlValidationWarning }"
            />
            <div v-if="urlValidationError" class="validation-message error">
              {{ urlValidationError }}
            </div>
            <div
              v-if="urlValidationWarning && !urlValidationError"
              class="validation-message warning"
            >
              ⚠️ {{ urlValidationWarning }}
            </div>
          </div>

          <CollapsibleSection
            v-model:open="showAdvanced"
            title="Advanced settings"
            :summary="apiPrefixSummary"
            class="advanced-section"
          >
            <div class="form-group">
              <label for="server-api-path-prefix">API Path Prefix (optional)</label>
              <input
                id="server-api-path-prefix"
                class="input"
                v-model="apiPathPrefixInput"
                :placeholder="DEFAULT_API_PATH_PREFIX"
              />
              <p class="form-help">
                Path appended to the Base URL to reach the openEHR REST API. Leave empty for
                <code>{{ DEFAULT_API_PATH_PREFIX }}</code> (EHRBase, Better Platform). Use a custom
                path such as <code>/openehr/v1</code> if your server exposes the API elsewhere, or
                <code>/</code> if the Base URL already is the API root.
              </p>
              <p class="form-help api-root-preview" data-testid="api-root-preview">
                Requests go to: <code>{{ apiRootPreview }}/ehr</code>
              </p>
            </div>
          </CollapsibleSection>

          <div class="form-group">
            <SearchableSelect
              label="Server Type"
              :options="SERVER_TYPE_OPTIONS"
              :model-value="form.server_type || null"
              placeholder="Select a server type…"
              search-placeholder="Filter server types..."
              @update:model-value="setServerType"
            >
              <template #option="{ option }">
                <span class="type-option-label">{{ option.label }}</span>
              </template>
            </SearchableSelect>
            <p
              v-if="serverTypeError"
              class="detect-result detect-error"
              role="alert"
              data-testid="server-type-error"
            >
              {{ serverTypeError }}
            </p>
            <div class="detect-row">
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                data-testid="detect-server-type"
                :disabled="detecting || !form.base_url.trim()"
                @click="detectType"
              >
                <SparkleIcon />
                <!-- Both labels share one grid cell so the button is always as wide as the
                     longer one; swapping text never resizes it or reflows the hint. -->
                <span class="detect-label">
                  <span :class="{ 'detect-label-hidden': detecting }">Auto-detect</span>
                  <span :class="{ 'detect-label-hidden': !detecting }">Detecting…</span>
                </span>
              </button>
              <span class="form-help detect-hint">
                Probes the Base URL (and the credentials above, if set) to identify the server.
              </span>
            </div>
            <output
              v-if="detection"
              class="detect-result"
              :class="`confidence-${detection.confidence}`"
              data-testid="detect-result"
            >
              Detected <strong>{{ detectedSummary }}</strong> ({{
                detection.confidence
              }}
              confidence): {{ detection.evidence }}.
              <template v-if="detection.confidence === 'low'">
                Pick the type manually if this is wrong.
              </template>
            </output>
            <p
              v-if="detectionError"
              class="detect-result detect-error"
              data-testid="detect-error"
              role="alert"
            >
              {{ detectionError }}
            </p>
          </div>

          <div class="form-group">
            <SearchableSelect
              label="Authentication"
              :options="AUTH_TYPE_OPTIONS"
              :model-value="form.auth_method.type"
              search-placeholder="Filter auth methods..."
              @update:model-value="(type) => type && setAuthType(type)"
            />
          </div>

          <template v-if="form.auth_method.type === 'basic'">
            <div class="form-group">
              <label for="server-username">Username</label>
              <input id="server-username" class="input" v-model="basicUsername" />
            </div>
            <div class="form-group">
              <label for="server-password">Password</label>
              <input
                id="server-password"
                class="input"
                type="password"
                v-model="basicPassword"
                :placeholder="
                  existingProfileHasPassword()
                    ? 'Password saved securely (leave empty to keep)'
                    : ''
                "
              />
              <p v-if="existingProfileHasPassword()" class="form-help secure-hint">
                <LockIcon />
                Password is stored securely. Leave empty to keep the existing password.
              </p>
            </div>
          </template>

          <template v-if="form.auth_method.type === 'bearer'">
            <div class="form-group">
              <label for="server-token">Token</label>
              <input
                id="server-token"
                type="password"
                autocomplete="off"
                class="input"
                v-model="bearerToken"
                :placeholder="
                  existingProfileHasToken() ? 'Token saved securely (leave empty to keep)' : ''
                "
              />
              <p v-if="existingProfileHasToken()" class="form-help secure-hint">
                <LockIcon />
                Token is stored securely. Leave empty to keep the existing token.
              </p>
            </div>
          </template>

          <template v-if="supportsAdminCredentials">
            <hr class="form-divider" />
            <div class="form-group">
              <SearchableSelect
                :label="adminCredentialsLabel"
                :options="ADMIN_AUTH_TYPE_OPTIONS"
                :model-value="form.admin_auth_method ? form.admin_auth_method.type : 'none_admin'"
                search-placeholder="Filter auth methods..."
                @update:model-value="(type) => type && setAdminAuthType(type)"
              />
            </div>

            <template v-if="form.admin_auth_method?.type === 'basic'">
              <div class="form-group">
                <label for="server-admin-username">Admin Username</label>
                <input id="server-admin-username" class="input" v-model="adminBasicUsername" />
              </div>
              <div class="form-group">
                <label for="server-admin-password">Admin Password</label>
                <input
                  id="server-admin-password"
                  class="input"
                  type="password"
                  v-model="adminBasicPassword"
                  :placeholder="
                    existingProfileHasAdminPassword()
                      ? 'Password saved securely (leave empty to keep)'
                      : ''
                  "
                />
                <p v-if="existingProfileHasAdminPassword()" class="form-help secure-hint">
                  <LockIcon />
                  Password is stored securely. Leave empty to keep the existing password.
                </p>
              </div>
            </template>

            <template v-if="form.admin_auth_method?.type === 'bearer'">
              <div class="form-group">
                <label for="server-admin-token">Admin Token</label>
                <input
                  id="server-admin-token"
                  type="password"
                  autocomplete="off"
                  class="input"
                  v-model="adminBearerToken"
                  :placeholder="
                    existingProfileHasAdminToken()
                      ? 'Token saved securely (leave empty to keep)'
                      : ''
                  "
                />
                <p v-if="existingProfileHasAdminToken()" class="form-help secure-hint">
                  <LockIcon />
                  Token is stored securely. Leave empty to keep the existing token.
                </p>
              </div>
            </template>
          </template>

          <hr class="form-divider" />
          <div class="form-group">
            <TerminologyServerSelect
              v-model="form.terminology_url"
              label="Terminology Server URL (optional)"
              :fallback-url="globalTerminologyUrl"
              :placeholder="
                globalTerminologyUrl
                  ? `Using global default: ${globalTerminologyUrl}`
                  : 'No global default configured'
              "
            />
            <p class="form-help">
              Overrides the global default for this profile. Leave empty to use the global setting.
            </p>
          </div>

          <div class="dialog-footer">
            <div v-if="testResult" class="test-result success">{{ testResult }}</div>
            <div v-if="testError" class="test-result error">{{ testError }}</div>
            <div v-if="saveFailureDir" class="test-result hint" data-testid="save-failure-hint">
              <p>
                The profile couldn't be saved to the app's data folder. Create this folder yourself
                in File Explorer (or check that antivirus or folder permissions aren't blocking it),
                then press Save again:
              </p>
              <p class="hint-path">
                <code>{{ saveFailureDir }}</code>
                <CopyButton :text="saveFailureDir" title="Copy folder path" />
              </p>
            </div>

            <div class="dialog-actions">
              <button type="button" class="btn" @click="testConnection">Test Connection</button>
              <button type="button" class="btn btn-secondary" @click="handleClose">Cancel</button>
              <button type="submit" class="btn btn-primary" :disabled="saving">
                {{ saving ? "Saving..." : "Save" }}
              </button>
            </div>
          </div>
        </form>
      </div>
    </dialog>
  </div>
</template>

<style scoped>
.type-option-label {
  overflow: hidden;
  text-overflow: ellipsis;
}

.dialog-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.6);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.dialog {
  background: var(--color-bg);
  border-radius: var(--radius);
  width: 90%;
  max-width: 600px;
  max-height: 90vh;
  overflow: auto;
  /* Keeps a focused or scrolled-to field clear of the pinned footer. */
  scroll-padding-bottom: 96px;
  box-shadow: 0 10px 40px rgba(0, 0, 0, 0.4);
}

.dialog-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 20px 24px;
  border-bottom: 1px solid var(--color-border);
}

.dialog-header h2 {
  font-size: 18px;
  font-weight: 600;
  margin: 0;
}

.close-btn {
  background: none;
  border: none;
  font-size: 28px;
  color: var(--color-text-muted);
  cursor: pointer;
  padding: 0;
  width: 32px;
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
}
.close-btn:hover {
  background: var(--color-surface);
}

.dialog-body {
  padding: 24px;
}

.form-group {
  margin-bottom: 12px;
}
.form-group label,
/* SearchableSelect renders its own <label> (it owns the `for`/`id` pairing
   with its trigger), and scoped styles don't reach inside a child
   component — so match it explicitly rather than letting those three
   dropdowns' labels fall back to unstyled body text. */
.form-group :deep(.searchable-select-label) {
  display: block;
  font-size: 12px;
  font-weight: 600;
  color: var(--color-text-secondary);
  margin-bottom: 4px;
}
.form-group .input {
  width: 100%;
}

.advanced-section {
  margin-bottom: 16px;
}

.advanced-section :deep(.form-group) {
  margin-bottom: 0;
}

.form-help {
  margin-top: 4px;
  font-size: 12px;
  color: var(--color-text-muted);
  line-height: 1.4;
}

.form-help a {
  color: var(--color-primary);
  text-decoration: underline;
}

.form-help a:hover {
  text-decoration-thickness: 2px;
}

.form-help code {
  font-family: var(--font-mono, monospace);
  color: var(--color-text-secondary);
  overflow-wrap: anywhere;
}

.preset-info {
  display: flex;
  gap: 12px;
  margin-bottom: 16px;
  padding: 12px 16px;
  background: rgba(100, 149, 237, 0.08);
  border: 1px solid rgba(100, 149, 237, 0.2);
  border-radius: var(--radius);
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-text-secondary);
}
.preset-info-icon {
  flex-shrink: 0;
  color: rgba(100, 149, 237, 0.8);
}
.preset-info p {
  margin: 0;
}
/* Underlined at rest so the link does not rely on colour alone (WCAG 1.4.1). */
.preset-info a {
  color: var(--color-primary);
  font-weight: 500;
  text-decoration: underline;
  text-underline-offset: 2px;
}
.preset-info a:hover {
  color: var(--color-text);
}

.secure-hint {
  display: flex;
  /* Top-aligned, not centered: the sentence wraps to two lines in a narrow
     window, and a centered icon would then float beside the gap between
     them. */
  align-items: flex-start;
  gap: 5px;
  color: #22c55e;
}
.secure-hint svg {
  flex-shrink: 0;
  margin-top: 2px;
}

.form-divider {
  border: none;
  border-top: 1px solid var(--color-border);
  margin: 16px 0;
}

.detect-row {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 8px;
}
.detect-row .btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
  white-space: nowrap;
}
.detect-label {
  display: inline-grid;
  justify-items: center;
}
.detect-label > span {
  grid-area: 1 / 1;
}
.detect-label-hidden {
  visibility: hidden;
}
.detect-hint {
  margin: 0;
}
.detect-result {
  display: block;
  margin: 8px 0 0;
  padding: 6px 10px;
  border-radius: var(--radius);
  font-size: 12px;
  color: var(--color-text-secondary);
  border: 1px solid var(--color-border);
}
.detect-result.confidence-high {
  border-color: var(--color-success);
}
.detect-result.detect-error {
  color: var(--color-error);
  border-color: var(--color-error);
}

.test-result {
  margin-top: 12px;
  padding: 8px 12px;
  border-radius: var(--radius);
  font-size: 13px;
}
.test-result.success {
  background: rgba(107, 255, 142, 0.1);
  color: var(--color-success);
  border: 1px solid var(--color-success);
}
.test-result.error {
  background: rgba(255, 107, 107, 0.1);
  color: var(--color-error);
  border: 1px solid var(--color-error);
}

.test-result.hint {
  background: rgba(255, 255, 255, 0.05);
  color: var(--color-text-secondary);
  border: 1px solid var(--color-border);
}
.test-result.hint p {
  margin: 0 0 6px;
}
.hint-path {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 !important;
  word-break: break-all;
}

.validation-message {
  margin-top: 6px;
  padding: 6px 10px;
  border-radius: var(--radius);
  font-size: 12px;
  line-height: 1.4;
}
.validation-message.error {
  background: rgba(255, 107, 107, 0.1);
  color: var(--color-error);
  border: 1px solid var(--color-error);
}
.validation-message.warning {
  background: #7c4a03;
  color: #fef3c7;
  border: 1px solid #fbbf24;
}

.form-group .input.input-error {
  border-color: var(--color-error);
}
.form-group .input.input-warning {
  border-color: #fbbf24;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 12px;
  margin-top: 12px;
}

/* Stays at the bottom of the scrolling dialog; negative margins cover .dialog-body's padding. */
.dialog-footer {
  position: sticky;
  bottom: 0;
  margin: 24px -24px -24px;
  padding: 0 24px 16px;
  background: var(--color-bg);
  border-top: 1px solid var(--color-border);
}
</style>
