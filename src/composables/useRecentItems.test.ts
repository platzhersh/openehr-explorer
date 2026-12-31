import { afterEach, describe, expect, it, vi } from "vitest";

/** A fresh copy of the module over a fake localStorage that starts with `initial`. */
async function load(initial: string | null = null) {
  let value = initial;
  const setItem = vi.fn((_key: string, next: string) => {
    value = next;
  });
  vi.stubGlobal("localStorage", { getItem: () => value, setItem });
  vi.resetModules();
  const mod = await import("./useRecentItems");
  return { ...mod, setItem, stored: () => value };
}

describe("useRecentItems", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("lists the newest first and moves a repeat visit to the top", async () => {
    const { recordRecent, recentItems } = await load();
    recordRecent("s1", { kind: "ehr", id: "a" });
    recordRecent("s1", { kind: "template", id: "t" });
    recordRecent("s1", { kind: "ehr", id: "a" });
    expect(recentItems("s1")).toEqual([
      { kind: "ehr", id: "a" },
      { kind: "template", id: "t" },
    ]);
  });

  it("keeps servers apart and has nothing without an active server", async () => {
    const { recordRecent, recentItems } = await load();
    recordRecent("s1", { kind: "ehr", id: "a" });
    expect(recentItems("s2")).toEqual([]);
    expect(recentItems(null)).toEqual([]);
  });

  it("remembers at most a handful", async () => {
    const { recordRecent, recentItems, MAX_RECENT_ITEMS } = await load();
    for (let i = 0; i < MAX_RECENT_ITEMS + 4; i++) recordRecent("s1", { kind: "ehr", id: `e${i}` });
    const items = recentItems("s1");
    expect(items).toHaveLength(MAX_RECENT_ITEMS);
    expect(items[0]!.id).toBe(`e${MAX_RECENT_ITEMS + 3}`);
  });

  it("reads what an earlier run stored and ignores junk", async () => {
    const { recentItems } = await load(
      JSON.stringify({
        s1: [{ kind: "ehr", id: "a" }, { kind: "bogus", id: "x" }, { kind: "ehr" }, 7],
        s2: "nope",
      }),
    );
    expect(recentItems("s1")).toEqual([{ kind: "ehr", id: "a" }]);
    expect(recentItems("s2")).toEqual([]);
    const broken = await load("{not json");
    expect(broken.recentItems("s1")).toEqual([]);
  });

  it("persists, and clearing forgets every server", async () => {
    const { recordRecent, clearRecent, recentItems, stored } = await load();
    recordRecent("s1", { kind: "ehr", id: "a" });
    expect(JSON.parse(stored()!)).toEqual({ s1: [{ kind: "ehr", id: "a" }] });
    clearRecent();
    expect(recentItems("s1")).toEqual([]);
    expect(JSON.parse(stored()!)).toEqual({});
  });

  it("keeps working when storage is denied", async () => {
    const { recordRecent, recentItems, setItem } = await load();
    setItem.mockImplementation(() => {
      throw new Error("denied");
    });
    recordRecent("s1", { kind: "ehr", id: "a" });
    expect(recentItems("s1")).toEqual([{ kind: "ehr", id: "a" }]);
  });
});
