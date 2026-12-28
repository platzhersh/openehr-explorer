import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useSettingsStore } from "./settings";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  classifyConnectionError,
  classifyCredentialBackend,
  endpointCategory,
  errorStatusClass,
  isCredentialError,
  majorMinor,
} from "../lib/analyticsProps";

/** Public profile returned from the backend — secrets are NOT included. */
export interface ServerProfile {
  id: string;
  name: string;
  base_url: string;
  server_type: "ehrbase" | "better_platform" | "ferro_ehr" | "generic";
  auth_method:
    | { type: "none" }
    | { type: "basic"; username: string; has_password: boolean }
    | { type: "bearer"; has_token: boolean };
  admin_auth_method?:
    | { type: "none" }
    | { type: "basic"; username: string; has_password: boolean }
    | { type: "bearer"; has_token: boolean }
    | null;
  terminology_url?: string | null;
  /** Path appended to base_url to reach the openEHR REST root. null/empty → DEFAULT_API_PATH_PREFIX. */
  api_path_prefix?: string | null;
  credential_backend: string;
  is_default: boolean;
  /** Stored secret could not be read (e.g. keychain access denied); re-enter it or allow access. */
  credentials_unavailable?: boolean;
}

/** Input profile sent to the backend during save — includes credential values. */
/** Result of `detect_server_type` — see ADR-0036. */
export interface DetectedServerType {
  server_type: ServerProfileInput["server_type"];
  confidence: "high" | "medium" | "low";
  evidence: string;
  version: string | null;
}

export interface ServerProfileInput {
  id: string;
  name: string;
  base_url: string;
  server_type: "ehrbase" | "better_platform" | "ferro_ehr" | "generic";
  auth_method:
    | { type: "none" }
    | { type: "basic"; username: string; password: string }
    | { type: "bearer"; token: string };
  admin_auth_method?:
    | { type: "none" }
    | { type: "basic"; username: string; password: string }
    | { type: "bearer"; token: string }
    | null;
  terminology_url?: string | null;
  /** Path appended to base_url to reach the openEHR REST root. null/empty → DEFAULT_API_PATH_PREFIX. */
  api_path_prefix?: string | null;
}

export interface ServerVersionInfo {
  server_version: string | null;
  ehrbase_version: string | null;
  sdk_version: string | null;
  archie_version: string | null;
  jvm_version: string | null;
  os_version: string | null;
  postgres_version: string | null;
}

/** Probe a server to identify its vendor (ADR-0036). Stateless, so it lives outside the store. */
async function detectServerType(profile: ServerProfileInput): Promise<DetectedServerType> {
  return await invoke<DetectedServerType>("detect_server_type", { profile });
}

export const useServerStore = defineStore("server", () => {
  const profiles = ref<ServerProfile[]>([]);
  const activeServerId = ref<string | null>(null);
  const connectionStatus = ref<Record<string, "connected" | "error" | "unknown">>({});
  const versionInfo = ref<Record<string, ServerVersionInfo>>({});

  const activeServer = computed(
    () => profiles.value.find((p) => p.id === activeServerId.value) ?? null,
  );

  // Lazy-imported (like useAnalytics below) to avoid a cycle with the settings
  // store and analytics composable. Consent-gated, deduped, enums only.
  async function reportFailure(
    event: "credential_error",
    props: Record<string, string>,
  ): Promise<void> {
    const mod = await import("../lib/failureReport");
    mod.reportFailure(event, props);
  }

  /** Report (consent-gated, deduped) that a profile's stored secret could not be read. */
  function reportUnreadableCredentials() {
    const unreadable = profiles.value.find((p) => p.credentials_unavailable);
    if (!unreadable) return;
    void reportFailure("credential_error", {
      operation: "read",
      backend: classifyCredentialBackend(unreadable.credential_backend),
    });
  }

  async function loadProfiles() {
    profiles.value = await invoke<ServerProfile[]>("list_server_profiles");
    // Before settings load, consent still holds its default (off) and the event
    // would be dropped. App.vue calls `reportUnreadableCredentials` once they have.
    if (useSettingsStore().loaded) reportUnreadableCredentials();
    if (profiles.value.length > 0 && !activeServerId.value) {
      const defaultProfile = profiles.value.find((p) => p.is_default);
      activeServerId.value = defaultProfile?.id ?? profiles.value[0].id;
    }
  }

  async function saveProfile(profile: ServerProfileInput) {
    try {
      profiles.value = await invoke<ServerProfile[]>("save_server_profile", { profile });
    } catch (e) {
      if (isCredentialError(e)) {
        const backend = await invoke<string>("get_credential_backend").catch(() => null);
        void reportFailure("credential_error", {
          operation: "store",
          backend: classifyCredentialBackend(backend),
        });
      }
      throw e;
    }
    if (!activeServerId.value) {
      activeServerId.value = profile.id;
    }
  }

  async function deleteProfile(id: string) {
    profiles.value = await invoke<ServerProfile[]>("delete_server_profile", { id });
    if (activeServerId.value === id) {
      activeServerId.value = profiles.value[0]?.id ?? null;
    }
  }

  // Coarse analytics only — the CDR platform type and its major.minor version,
  // never the URL, host, or credentials. Runs detached so the (extra) version
  // request never delays the connection result. Lazy-imported to avoid a cycle
  // between the server store and the analytics composable.
  async function trackConnected(profile: ServerProfile) {
    const version = await fetchServerVersion(profile.id);
    const serverVersion = majorMinor(version?.ehrbase_version ?? version?.server_version);
    const { useAnalytics } = await import("../composables/useAnalytics");
    void useAnalytics().track("server_connected", {
      server_type: profile.server_type,
      auth_method: profile.auth_method.type,
      ...(serverVersion ? { server_version: serverVersion } : {}),
    });
  }

  async function testConnection(profileId: string): Promise<string> {
    const profile = profiles.value.find((p) => p.id === profileId);
    try {
      const result = await invoke<string>("test_server_connection", { profileId });
      connectionStatus.value[profileId] = "connected";

      if (profile) void trackConnected(profile);
      else void fetchServerVersion(profileId);

      return result;
    } catch (e) {
      connectionStatus.value[profileId] = "error";
      if (profile) {
        const { useAnalytics } = await import("../composables/useAnalytics");
        void useAnalytics().track("server_connection_failed", {
          server_type: profile.server_type,
          auth_method: profile.auth_method.type,
          reason: classifyConnectionError(e),
        });
      }
      throw e;
    }
  }

  async function testUnsavedConnection(profile: ServerProfileInput): Promise<string> {
    const result = await invoke<string>("test_unsaved_connection", { profile });
    return result;
  }

  function setActiveServer(id: string) {
    activeServerId.value = id;
  }

  async function setDefaultProfile(id: string) {
    profiles.value = await invoke<ServerProfile[]>("set_default_server_profile", { id });
  }

  async function fetchServerVersion(profileId: string): Promise<ServerVersionInfo | null> {
    try {
      const version = await invoke<ServerVersionInfo>("get_server_version", { profileId });
      versionInfo.value[profileId] = version;
      return version;
    } catch (e) {
      console.error("Failed to fetch server version:", e);
      return null;
    }
  }

  // Every backend HTTP call goes through `send_instrumented`, which emits a
  // `cdr-inspector-entry` event (url + status) regardless of which command
  // triggered it — see src-tauri/src/inspector.rs. We piggyback on that same
  // event to keep the sidebar connection indicator live: any successful
  // response marks its server "connected", any 4xx marks it "error", without
  // requiring every command to separately report connection health.
  function findProfileForUrl(url: string): ServerProfile | null {
    // Avoid a `+`-quantified regex here (flagged by static analysis as
    // superlinear-backtracking-prone) — a simple loop strips the same
    // trailing slashes in linear time.
    const stripTrailingSlash = (s: string) => {
      let end = s.length;
      while (end > 0 && s[end - 1] === "/") end--;
      return s.slice(0, end);
    };

    // Match against the longest base_url prefix so two profiles that share a
    // host (but differ by path) resolve to the more specific one.
    let matched: ServerProfile | null = null;
    let matchedBaseLength = -1;
    for (const profile of profiles.value) {
      const base = stripTrailingSlash(profile.base_url);
      if (base && url.startsWith(base) && base.length > matchedBaseLength) {
        matched = profile;
        matchedBaseLength = base.length;
      }
    }
    return matched;
  }

  function updateConnectionFromRequest(url: string, status: number) {
    const matched = findProfileForUrl(url);
    if (!matched) return;

    if (status >= 400 && status < 500) {
      connectionStatus.value[matched.id] = "error";
    } else if (status < 400) {
      connectionStatus.value[matched.id] = "connected";
    }
  }

  // `api_error` (OEH-154): one event per distinct (server type, endpoint
  // category, method, status class) per session, capped overall, so a failing
  // CDR can't burn through the Aptabase quota. Carries only enum values.
  const MAX_API_ERROR_EVENTS = 20;
  const seenApiErrors = new Set<string>();

  async function trackApiError(entry: {
    url: string;
    method?: string;
    status: number;
    state: string;
  }) {
    const statusClass = errorStatusClass(entry.state, entry.status);
    if (!statusClass) return;
    const profile = findProfileForUrl(entry.url);
    if (!profile) return;
    const category = endpointCategory(entry.url);
    const method = (entry.method ?? "").toUpperCase();
    const key = [profile.server_type, category, method, statusClass].join("|");
    if (seenApiErrors.has(key) || seenApiErrors.size >= MAX_API_ERROR_EVENTS) return;
    seenApiErrors.add(key);
    const { useAnalytics } = await import("../composables/useAnalytics");
    void useAnalytics().track("api_error", {
      server_type: profile.server_type,
      category,
      method: ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD"].includes(method) ? method : "OTHER",
      status_class: statusClass,
    });
  }

  let unlistenRequests: UnlistenFn | null = null;

  async function startTrackingRequests() {
    if (unlistenRequests) return;
    unlistenRequests = await listen<{
      url: string;
      method?: string;
      status: number;
      state: string;
    }>("cdr-inspector-entry", (event) => {
      // Transport failures are errors for analytics, but carry no HTTP status.
      if (event.payload.state === "failed") void trackApiError(event.payload);
      // In-flight and transport-failed entries carry no HTTP status.
      if (event.payload.state !== "complete") return;
      updateConnectionFromRequest(event.payload.url, event.payload.status);
      void trackApiError(event.payload);
    });
  }

  function stopTrackingRequests() {
    if (unlistenRequests) {
      unlistenRequests();
      unlistenRequests = null;
    }
  }

  return {
    profiles,
    activeServerId,
    activeServer,
    connectionStatus,
    versionInfo,
    loadProfiles,
    reportUnreadableCredentials,
    saveProfile,
    deleteProfile,
    testConnection,
    testUnsavedConnection,
    detectServerType,
    setActiveServer,
    setDefaultProfile,
    fetchServerVersion,
    startTrackingRequests,
    stopTrackingRequests,
  };
});
