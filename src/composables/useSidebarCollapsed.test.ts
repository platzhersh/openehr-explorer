import { afterEach, describe, expect, it, vi } from "vitest";

/** Load a fresh copy of the module against a fake window of the given width class. */
async function load(narrow: boolean, stored: string | null = null) {
  let onChange: ((e: { matches: boolean }) => void) | undefined;
  const setItem = vi.fn();
  vi.stubGlobal("localStorage", { getItem: () => stored, setItem });
  vi.stubGlobal("window", {
    matchMedia: () => ({
      matches: narrow,
      addEventListener: (_: string, listener: typeof onChange) => (onChange = listener),
    }),
  });
  vi.resetModules();
  const { useSidebarCollapsed } = await import("./useSidebarCollapsed");
  return { ...useSidebarCollapsed(), setItem, resize: (n: boolean) => onChange!({ matches: n }) };
}

describe("useSidebarCollapsed", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("starts collapsed in a narrow window without changing the saved preference", async () => {
    const sidebar = await load(true);
    expect(sidebar.collapsed.value).toBe(true);
    sidebar.toggle();
    expect(sidebar.collapsed.value).toBe(false);
    expect(sidebar.setItem).not.toHaveBeenCalled();
  });

  it("uses and saves the preference in a wide window", async () => {
    const sidebar = await load(false);
    expect(sidebar.collapsed.value).toBe(false);
    sidebar.toggle();
    expect(sidebar.collapsed.value).toBe(true);
    expect(sidebar.setItem).toHaveBeenCalledWith("sidebar-collapsed", "1");
  });

  it("follows the window as it is resized", async () => {
    const sidebar = await load(false);
    sidebar.resize(true);
    expect(sidebar.collapsed.value).toBe(true);
    sidebar.resize(false);
    expect(sidebar.collapsed.value).toBe(false);
  });
});
