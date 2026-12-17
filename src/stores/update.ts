import { defineStore } from "pinia";
import { ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { reportFailure } from "../lib/failureReport";
import { classifyConnectionError } from "../lib/analyticsProps";
import { useAnalytics } from "../composables/useAnalytics";

export type UpdateCheckStatus = "idle" | "checking" | "up-to-date" | "available" | "error";

/**
 * Shared update-check state. Both the startup banner (`UpdateNotification.vue`)
 * and manual triggers (Settings page button, native "Check for Updates…" menu
 * item) go through this single store so there's one source of truth for
 * "is an update available" — triggering a check from any surface updates
 * every other surface too.
 */
export const useUpdateStore = defineStore("update", () => {
  // IMPORTANT: must be shallowRef, not ref. `Update` extends the Tauri
  // `Resource` class, which stores its `rid` in a WeakMap keyed by `this`
  // (TypeScript's private-field emulation). A plain `ref()` deep-wraps the
  // object in a reactive Proxy, so later calls like `update.value.rid` run
  // with `this` bound to the Proxy — a different object than the one used
  // as the WeakMap key — and throw "Cannot read private member from an
  // object whose class did not declare it". shallowRef keeps the raw
  // instance intact while still being reactive when `.value` is reassigned.
  const update = shallowRef<Update | null>(null);
  const status = ref<UpdateCheckStatus>("idle");
  const error = ref<string | null>(null);
  const dismissed = ref(false);

  // False on Linux systems without dpkg (e.g. Omarchy/Arch): the updater's
  // .deb flow would fail, so the UI points to the package manager instead.
  const canSelfUpdate = ref(true);

  const downloading = ref(false);
  const downloadedBytes = ref(0);
  const totalBytes = ref(0);

  async function checkForUpdates() {
    status.value = "checking";
    error.value = null;
    try {
      canSelfUpdate.value = await invoke<boolean>("can_self_update").catch(() => true);
      const result = await check();
      if (result?.available) {
        update.value = result;
        status.value = "available";
        dismissed.value = false;
      } else {
        update.value = null;
        status.value = "up-to-date";
      }
    } catch (err) {
      error.value = err instanceof Error ? err.message : String(err);
      status.value = "error";
      reportFailure("update_failed", { stage: "check", reason: classifyConnectionError(err) });
    }
  }

  async function downloadAndInstall() {
    if (!update.value || !canSelfUpdate.value) return;
    // Before the download starts, so abandoned/failed installs still count as a click.
    void useAnalytics().track("update_install_clicked", {
      from_version: update.value.currentVersion,
      to_version: update.value.version,
    });
    downloading.value = true;
    error.value = null;
    downloadedBytes.value = 0;
    totalBytes.value = 0;

    let stage: "install" | "relaunch" = "install";
    try {
      await update.value.downloadAndInstall((event) => {
        if (event.event === "Started") {
          totalBytes.value = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloadedBytes.value += event.data.chunkLength;
        }
      });
      // On macOS/Linux the current binary has been replaced; relaunch to pick
      // up the new version. On Windows the NSIS installer takes over.
      stage = "relaunch";
      await relaunch();
    } catch (err) {
      error.value = err instanceof Error ? err.message : String(err);
      downloading.value = false;
      reportFailure("update_failed", { stage, reason: classifyConnectionError(err) });
    }
  }

  function dismiss() {
    dismissed.value = true;
  }

  return {
    update,
    status,
    error,
    dismissed,
    canSelfUpdate,
    downloading,
    downloadedBytes,
    totalBytes,
    checkForUpdates,
    downloadAndInstall,
    dismiss,
  };
});
