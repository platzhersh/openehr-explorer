import { describe, expect, it } from "vitest";
import { nextTrapIndex } from "./useFocusTrap";

describe("nextTrapIndex", () => {
  it("lets the browser move focus inside the trap", () => {
    expect(nextTrapIndex(3, 0, false)).toBeNull();
    expect(nextTrapIndex(3, 1, false)).toBeNull();
    expect(nextTrapIndex(3, 2, true)).toBeNull();
  });

  it("wraps forward from the last element to the first", () => {
    expect(nextTrapIndex(3, 2, false)).toBe(0);
  });

  it("wraps backward from the first element to the last", () => {
    expect(nextTrapIndex(3, 0, true)).toBe(2);
  });

  it("pulls focus in from outside the trap", () => {
    expect(nextTrapIndex(3, -1, false)).toBe(0);
    expect(nextTrapIndex(3, -1, true)).toBe(2);
  });

  it("wraps onto itself with a single focusable element", () => {
    expect(nextTrapIndex(1, 0, false)).toBe(0);
    expect(nextTrapIndex(1, 0, true)).toBe(0);
  });

  it("swallows Tab when nothing is focusable", () => {
    expect(nextTrapIndex(0, -1, false)).toBe(-1);
  });
});
