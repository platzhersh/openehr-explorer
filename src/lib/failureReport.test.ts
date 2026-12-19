import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

const track = vi.fn().mockResolvedValue(undefined);
vi.mock("../composables/useAnalytics", () => ({ useAnalytics: () => ({ track }) }));

import { useSettingsStore } from "../stores/settings";

describe("reportFailure", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    track.mockClear();
    vi.resetModules();
  });

  it("sends nothing without consent and does not consume the budget", async () => {
    const { reportFailure } = await import("./failureReport");
    reportFailure("update_failed", { stage: "check", reason: "network" });
    expect(track).not.toHaveBeenCalled();
    useSettingsStore().settings.analytics_enabled = true;
    reportFailure("update_failed", { stage: "check", reason: "network" });
    expect(track).toHaveBeenCalledTimes(1);
  });

  it("dedupes identical events and caps distinct ones", async () => {
    const { reportFailure, MAX_FAILURE_EVENTS_PER_SESSION } = await import("./failureReport");
    useSettingsStore().settings.analytics_enabled = true;
    reportFailure("startup_error", { stage: "profiles", reason: "other" });
    reportFailure("startup_error", { reason: "other", stage: "profiles" });
    expect(track).toHaveBeenCalledTimes(1);
    for (let i = 0; i < MAX_FAILURE_EVENTS_PER_SESSION + 5; i++) {
      reportFailure("credential_error", { operation: "store", backend: `b${i}` });
    }
    expect(track).toHaveBeenCalledTimes(MAX_FAILURE_EVENTS_PER_SESSION);
  });
});
