import { describe, expect, it } from "vitest";
import { CHILD_PAGE_SIZE, nextShown, visibleChildCount } from "./jsonTreeLimits";

describe("visibleChildCount", () => {
  it("renders everything when the node is smaller than one page", () => {
    expect(visibleChildCount(5, CHILD_PAGE_SIZE, false)).toBe(5);
  });

  it("caps a large node at the shown count", () => {
    expect(visibleChildCount(1000, CHILD_PAGE_SIZE, false)).toBe(CHILD_PAGE_SIZE);
  });

  it("never exceeds the total", () => {
    expect(visibleChildCount(150, 300, false)).toBe(150);
  });

  it("shows every child while searching so matches are not hidden", () => {
    expect(visibleChildCount(1000, CHILD_PAGE_SIZE, true)).toBe(1000);
  });

  it("never returns a negative count", () => {
    expect(visibleChildCount(10, -5, false)).toBe(0);
  });
});

describe("nextShown", () => {
  it("reveals one more page", () => {
    expect(nextShown(CHILD_PAGE_SIZE, 1000)).toBe(CHILD_PAGE_SIZE * 2);
  });

  it("stops at the total", () => {
    expect(nextShown(950, 1000)).toBe(1000);
  });
});
