import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import { useSettingsStore, type GlobalSettings } from "./settings";
import { useTourStore } from "./tour";

describe("tour store preference question", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
    invokeMock.mockImplementation(
      async (_cmd: string, args: { settings: GlobalSettings }) => args.settings,
    );
  });

  it("asks before the first auto-start instead of starting a tour", () => {
    const tours = useTourStore();
    expect(tours.maybeAutoStartIntro()).toBe(true);
    expect(tours.preferencePending).toBe(true);
    expect(tours.activeTourId).toBeNull();
    tours.maybeAutoStart("ehrs");
    expect(tours.activeTourId).toBeNull();
  });

  it("never asks again once answered, and 'no' disables tours", async () => {
    const tours = useTourStore();
    tours.maybeAutoStartIntro();
    await tours.answerPreference(false);
    const { settings } = useSettingsStore();
    expect(settings.tours_enabled).toBe(false);
    expect(settings.tours_preference_asked).toBe(true);
    expect(tours.preferencePending).toBe(false);
    expect(tours.maybeAutoStartIntro()).toBe(false);
    expect(tours.preferencePending).toBe(false);
  });

  it("'yes' lets the intro tour start", async () => {
    const tours = useTourStore();
    tours.maybeAutoStartIntro();
    await tours.answerPreference(true);
    expect(tours.maybeAutoStartIntro()).toBe(true);
    expect(tours.activeTourId).not.toBeNull();
  });
});

describe("tour store preference save failure", () => {
  it("keeps the question open and unanswered when saving fails", async () => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
    invokeMock.mockRejectedValue(new Error("disk full"));
    const tours = useTourStore();
    tours.maybeAutoStartIntro();
    await expect(tours.answerPreference(false)).rejects.toThrow("disk full");
    expect(tours.preferencePending).toBe(true);
    expect(useSettingsStore().settings.tours_preference_asked).toBe(false);
  });
});

describe("tour store answerPreferenceForSession", () => {
  it("applies the choice in memory without saving, so the app is never blocked", () => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
    const tours = useTourStore();
    tours.maybeAutoStartIntro();
    tours.answerPreferenceForSession(false);
    expect(tours.preferencePending).toBe(false);
    expect(tours.toursEnabled).toBe(false);
    expect(useSettingsStore().settings.tours_enabled).toBe(true); // stored value untouched
    expect(invokeMock).not.toHaveBeenCalled();
    expect(tours.maybeAutoStartIntro()).toBe(false);
    expect(tours.preferencePending).toBe(false);
  });
});

describe("session-only answer is never persisted", () => {
  it("later whole-object saves don't carry it", async () => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
    invokeMock.mockImplementation(
      async (_c: string, a: { settings: GlobalSettings }) => a.settings,
    );
    const tours = useTourStore();
    tours.maybeAutoStartIntro();
    tours.answerPreferenceForSession(false);
    tours.start("app-intro");
    await tours.finish(); // saves completed_tours via a whole-object save
    const saved = invokeMock.mock.calls[0][1].settings as GlobalSettings;
    expect(saved.tours_preference_asked).toBe(false);
    expect(saved.tours_enabled).toBe(true);
  });
});
