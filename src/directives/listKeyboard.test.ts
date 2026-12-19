import { describe, expect, it } from "vitest";
import { nextListIndex } from "./listKeyboard";

describe("nextListIndex", () => {
  it("moves one row with the vertical arrows and clamps at the ends", () => {
    expect(nextListIndex("ArrowDown", 1, 4)).toBe(2);
    expect(nextListIndex("ArrowDown", 3, 4)).toBe(3);
    expect(nextListIndex("ArrowUp", 2, 4)).toBe(1);
    expect(nextListIndex("ArrowUp", 0, 4)).toBe(0);
  });

  it("jumps with Home and End", () => {
    expect(nextListIndex("Home", 2, 4)).toBe(0);
    expect(nextListIndex("End", 0, 4)).toBe(3);
  });

  it("ignores other keys, an empty list and an unknown row", () => {
    expect(nextListIndex("ArrowLeft", 1, 4)).toBeNull();
    expect(nextListIndex("Enter", 1, 4)).toBeNull();
    expect(nextListIndex("ArrowDown", 0, 0)).toBeNull();
    expect(nextListIndex("ArrowDown", -1, 4)).toBeNull();
  });
});
