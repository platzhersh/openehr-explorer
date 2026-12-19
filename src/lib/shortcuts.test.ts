import { describe, expect, it } from "vitest";
import { navItems } from "./navShortcuts";
import { isEditableTarget, keyLabel, shortcutGroups } from "./shortcuts";

describe("shortcutGroups", () => {
  it("lists one Mod+N entry per sidebar tab, in tab order", () => {
    const go = shortcutGroups()[0]!;
    const tabs = go.entries.filter((e) => /^[1-9]$/.test(e.keys[1] ?? ""));
    expect(tabs.map((e) => e.action)).toEqual(navItems.map((n) => n.label));
    expect(tabs.map((e) => e.keys[1])).toEqual(navItems.map((_, i) => String(i + 1)));
  });

  it("has no empty group and no entry without keys", () => {
    for (const group of shortcutGroups()) {
      expect(group.entries.length).toBeGreaterThan(0);
      for (const entry of group.entries) expect(entry.keys.length).toBeGreaterThan(0);
    }
  });
});

describe("keyLabel", () => {
  it("renders Mod as Cmd on macOS and Ctrl elsewhere", () => {
    expect(keyLabel("Mod", true)).toBe("⌘");
    expect(keyLabel("Mod", false)).toBe("Ctrl");
  });

  it("leaves ordinary keys alone", () => {
    expect(keyLabel("K", true)).toBe("K");
    expect(keyLabel("?", false)).toBe("?");
  });
});

describe("isEditableTarget", () => {
  it("is true for text entry elements", () => {
    expect(isEditableTarget({ tagName: "INPUT" })).toBe(true);
    expect(isEditableTarget({ tagName: "textarea" })).toBe(true);
    expect(isEditableTarget({ tagName: "SELECT" })).toBe(true);
    expect(isEditableTarget({ tagName: "DIV", isContentEditable: true })).toBe(true);
  });

  it("is true inside an editable ancestor", () => {
    expect(isEditableTarget({ tagName: "SPAN", closest: () => ({}) })).toBe(true);
  });

  it("is false for buttons, the page body and nothing", () => {
    expect(isEditableTarget({ tagName: "BUTTON", closest: () => null })).toBe(false);
    expect(isEditableTarget({ tagName: "BODY" })).toBe(false);
    expect(isEditableTarget(null)).toBe(false);
  });
});
