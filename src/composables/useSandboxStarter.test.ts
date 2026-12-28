import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { track, saveQuery } = vi.hoisted(() => ({
  track: vi.fn(),
  saveQuery: vi.fn(async () => {}),
}));
vi.mock("./useAnalytics", () => ({ useAnalytics: () => ({ track }) }));
vi.mock("../stores/query", () => ({ useQueryStore: () => ({ saveQuery }) }));

import { useSandboxStarter } from "./useSandboxStarter";

beforeEach(() => {
  setActivePinia(createPinia());
  track.mockClear();
  saveQuery.mockClear();
});

describe("seedSandbox", () => {
  it.each(["link", "menu", "welcome"] as const)("counts the preset with via=%s", async (via) => {
    await useSandboxStarter().seedSandbox("s1", "ehrbase_public", via);
    expect(track).toHaveBeenCalledWith("sandbox_preset_used", { preset: "ehrbase_public", via });
  });

  it("still counts the preset when saving the starter queries fails", async () => {
    saveQuery.mockRejectedValueOnce(new Error("disk full"));
    vi.spyOn(console, "error").mockImplementation(() => {});
    await useSandboxStarter().seedSandbox("s1", "ehrbase_public", "link");
    expect(track).toHaveBeenCalledTimes(1);
  });
});
