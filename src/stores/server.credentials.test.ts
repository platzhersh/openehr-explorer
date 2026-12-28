import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock, reportMock } = vi.hoisted(() => ({ invokeMock: vi.fn(), reportMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("../lib/failureReport", () => ({ reportFailure: reportMock }));

import { useServerStore } from "./server";
import { useSettingsStore } from "./settings";

const unreadable = {
  id: "p1",
  credential_backend: "os_keychain",
  credentials_unavailable: true,
};

describe("unreadable credential reporting", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
    reportMock.mockReset();
    invokeMock.mockResolvedValue([unreadable]);
  });

  it("is deferred until settings (and so consent) have loaded", async () => {
    const store = useServerStore();
    await store.loadProfiles();
    await vi.waitFor(() => expect(store.profiles).toHaveLength(1));
    expect(reportMock).not.toHaveBeenCalled();

    store.reportUnreadableCredentials();
    await vi.waitFor(() => expect(reportMock).toHaveBeenCalledTimes(1));
    expect(reportMock).toHaveBeenCalledWith("credential_error", {
      operation: "read",
      backend: "os_keychain",
    });
  });

  it("reports straight from loadProfiles once settings have loaded", async () => {
    useSettingsStore().loaded = true;
    await useServerStore().loadProfiles();
    await vi.waitFor(() => expect(reportMock).toHaveBeenCalledTimes(1));
  });

  it("reports nothing when every secret is readable", async () => {
    invokeMock.mockResolvedValue([{ ...unreadable, credentials_unavailable: false }]);
    useSettingsStore().loaded = true;
    await useServerStore().loadProfiles();
    await new Promise((r) => setTimeout(r, 0));
    expect(reportMock).not.toHaveBeenCalled();
  });
});
