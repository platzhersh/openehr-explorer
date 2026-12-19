import { describe, expect, it } from "vitest";
import { treeKeyAction, type TreeKeyState } from "./useTreeKeyboard";

const base: TreeKeyState = {
  index: 2,
  count: 5,
  expanded: null,
  parentIndex: 1,
  firstChildIndex: null,
};

describe("treeKeyAction", () => {
  it("moves between visible rows with the vertical arrows", () => {
    expect(treeKeyAction("ArrowDown", base)).toEqual({ type: "focus", index: 3 });
    expect(treeKeyAction("ArrowUp", base)).toEqual({ type: "focus", index: 1 });
  });

  it("stops at the first and last row", () => {
    expect(treeKeyAction("ArrowUp", { ...base, index: 0 })).toBeNull();
    expect(treeKeyAction("ArrowDown", { ...base, index: 4 })).toBeNull();
  });

  it("jumps with Home and End", () => {
    expect(treeKeyAction("Home", base)).toEqual({ type: "focus", index: 0 });
    expect(treeKeyAction("End", base)).toEqual({ type: "focus", index: 4 });
    expect(treeKeyAction("Home", { ...base, index: 0 })).toBeNull();
    expect(treeKeyAction("End", { ...base, index: 4 })).toBeNull();
  });

  it("ArrowRight expands a collapsed row", () => {
    expect(treeKeyAction("ArrowRight", { ...base, expanded: false })).toEqual({ type: "toggle" });
  });

  it("ArrowRight on an open row moves to its first child", () => {
    expect(treeKeyAction("ArrowRight", { ...base, expanded: true, firstChildIndex: 3 })).toEqual({
      type: "focus",
      index: 3,
    });
    expect(treeKeyAction("ArrowRight", { ...base, expanded: true })).toBeNull();
  });

  it("ArrowRight does nothing on a leaf", () => {
    expect(treeKeyAction("ArrowRight", base)).toBeNull();
  });

  it("ArrowLeft collapses an open row", () => {
    expect(treeKeyAction("ArrowLeft", { ...base, expanded: true })).toEqual({ type: "toggle" });
  });

  it("ArrowLeft on a collapsed row or a leaf moves to the parent", () => {
    expect(treeKeyAction("ArrowLeft", { ...base, expanded: false })).toEqual({
      type: "focus",
      index: 1,
    });
    expect(treeKeyAction("ArrowLeft", base)).toEqual({ type: "focus", index: 1 });
    expect(treeKeyAction("ArrowLeft", { ...base, parentIndex: null })).toBeNull();
  });

  it("ArrowLeft on an open row that cannot collapse moves to the parent", () => {
    expect(treeKeyAction("ArrowLeft", { ...base, expanded: true, locked: true })).toEqual({
      type: "focus",
      index: 1,
    });
    expect(
      treeKeyAction("ArrowLeft", { ...base, expanded: true, locked: true, parentIndex: null }),
    ).toBeNull();
  });

  it("ignores other keys", () => {
    expect(treeKeyAction("Enter", base)).toBeNull();
    expect(treeKeyAction("a", base)).toBeNull();
  });
});
