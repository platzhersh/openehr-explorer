import { beforeEach, describe, expect, it, vi } from "vitest";
import { clearDraft, draftKey, loadDraft, saveDraft } from "./compositionDraft";

const draft = {
  ehrId: "ehr-1",
  composerName: "Dr. Keller",
  language: "en",
  territory: "US",
  time: "",
  form: { "vitals/systolic|magnitude": 120 },
};

describe("compositionDraft", () => {
  // The unit tests run in Node, which has no localStorage.
  beforeEach(() => {
    const store = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
      removeItem: (key: string) => void store.delete(key),
    });
  });

  it("restores what was saved", () => {
    saveDraft("k", draft, 1000);
    expect(loadDraft("k", 2000)).toEqual({ ...draft, savedAt: 1000 });
  });

  it("ignores a draft older than a day", () => {
    saveDraft("k", draft, 0);
    expect(loadDraft("k", 24 * 60 * 60 * 1000)).toBeNull();
  });

  it("ignores missing and unreadable drafts", () => {
    expect(loadDraft("k")).toBeNull();
    localStorage.setItem("k", "{not json");
    expect(loadDraft("k")).toBeNull();
  });

  it("forgets a cleared draft", () => {
    saveDraft("k", draft);
    clearDraft("k");
    expect(loadDraft("k")).toBeNull();
  });

  it("keeps servers, templates and opening EHRs apart", () => {
    const keys = [
      draftKey("s1", "t"),
      draftKey("s2", "t"),
      draftKey("s1", "u"),
      draftKey("s1", "t", "ehr-1"),
    ];
    expect(new Set(keys).size).toBe(keys.length);
  });
});
