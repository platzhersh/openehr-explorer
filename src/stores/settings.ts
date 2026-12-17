import { defineStore } from "pinia";
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface GlobalSettings {
  version: number;
  terminology_server_url: string | null;
  check_updates_on_startup: boolean;
  analytics_enabled: boolean;
  analytics_consent_asked: boolean;
  /** Master toggle for auto-starting feature tours and the What's New modal. */
  tours_enabled: boolean;
  /** The one-time "show product tours?" question has been answered. */
  tours_preference_asked: boolean;
  /** IDs of feature tours the user has completed or skipped — see `src/lib/tours.ts`. */
  completed_tours: string[];
  /** App version the What's New modal was last shown/acknowledged for. */
  last_seen_version: string | null;
  /** App version of the previous launch (drives the `app_updated` analytics event). */
  last_launched_version: string | null;
  /** Send `User-Agent: openehr-explorer/<version>` on requests to CDRs. */
  send_user_agent: boolean;
  /** Start "Copy as code" snippets with a comment naming openEHR Explorer. */
  snippet_attribution: boolean;
  /** The one-time "How did you hear about us?" question was shown (OEH-178). */
  heard_about_us_asked: boolean;
  /** Run the optional local, read-only MCP server (OEH-189). */
  mcp_enabled: boolean;
  /** Port of the MCP server (127.0.0.1 only). */
  mcp_port: number;
}

export const useSettingsStore = defineStore("settings", () => {
  const settings = ref<GlobalSettings>({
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
  const loaded = ref(false);

  async function loadSettings() {
    settings.value = await invoke<GlobalSettings>("get_settings");
    loaded.value = true;
  }

  // Each save writes the whole file, so overlapping saves could land out of order
  // and revert a newer value. Run them one after another; a failure doesn't block later ones.
  let pendingSave: Promise<unknown> = Promise.resolve();

  function saveSettings(updated: GlobalSettings): Promise<void> {
    const save = pendingSave.then(async () => {
      settings.value = await invoke<GlobalSettings>("save_settings", { settings: updated });
    });
    pendingSave = save.catch(() => undefined);
    return save;
  }

  return {
    settings,
    loaded,
    loadSettings,
    saveSettings,
  };
});
