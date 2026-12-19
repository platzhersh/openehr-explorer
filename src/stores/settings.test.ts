import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import { useSettingsStore, type GlobalSettings } from "./settings";

function withTours(base: GlobalSettings, tours_enabled: boolean): GlobalSettings {
  return { ...base, tours_enabled };
}

describe("settings store saveSettings", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
  });

  it("writes one save after another, so the last call wins", async () => {
    const store = useSettingsStore();
    const base = store.settings;
    const order: string[] = [];
    let releaseFirst!: () => void;
    invokeMock.mockImplementationOnce(
      (_cmd: string, args: { settings: GlobalSettings }) =>
        new Promise((resolve) => {
          order.push("first-start");
          releaseFirst = () => {
            order.push("first-end");
            resolve(args.settings);
          };
        }),
    );
    invokeMock.mockImplementationOnce(async (_cmd: string, args: { settings: GlobalSettings }) => {
      order.push("second");
      return args.settings;
    });

    const first = store.saveSettings(withTours(base, false));
    const second = store.saveSettings(withTours(base, true));
    await Promise.resolve();
    // The second write must not start while the first is still in flight.
    expect(order).toEqual(["first-start"]);
    releaseFirst();
    await Promise.all([first, second]);
    expect(order).toEqual(["first-start", "first-end", "second"]);
    expect(store.settings.tours_enabled).toBe(true);
  });

  it("reports a failed save but still runs the next one", async () => {
    const store = useSettingsStore();
    invokeMock.mockRejectedValueOnce(new Error("disk full"));
    invokeMock.mockImplementationOnce(
      async (_cmd: string, args: { settings: GlobalSettings }) => args.settings,
    );

    await expect(store.saveSettings(withTours(store.settings, false))).rejects.toThrow("disk full");
    await store.saveSettings(withTours(store.settings, false));
    expect(store.settings.tours_enabled).toBe(false);
  });
});
