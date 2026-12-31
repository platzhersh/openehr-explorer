import { describe, expect, it } from "vitest";
import {
  computeTooltipPosition,
  readTooltipSpec,
  TOOLTIP_EDGE,
  TOOLTIP_GAP,
  tooltipKeyLabel,
} from "./tooltip";

const viewport = { width: 1000, height: 700 };
const tip = { width: 200, height: 40 };

describe("computeTooltipPosition", () => {
  it("centres below the anchor when there is room", () => {
    const p = computeTooltipPosition(
      { left: 400, top: 100, width: 40, height: 20 },
      tip,
      viewport,
      "bottom",
    );
    expect(p.placement).toBe("bottom");
    expect(p.left).toBe(420 - 100);
    expect(p.top).toBe(120 + TOOLTIP_GAP);
  });

  it("flips above when the bottom is cut off", () => {
    const p = computeTooltipPosition(
      { left: 400, top: 670, width: 40, height: 20 },
      tip,
      viewport,
      "bottom",
    );
    expect(p.placement).toBe("top");
    expect(p.top).toBe(670 - 40 - TOOLTIP_GAP);
  });

  it("flips a right-hand tooltip to the left at the window's right edge", () => {
    const p = computeTooltipPosition(
      { left: 940, top: 300, width: 40, height: 20 },
      tip,
      viewport,
      "right",
    );
    expect(p.placement).toBe("left");
  });

  it("clamps horizontally so a right-edge control never overflows", () => {
    const p = computeTooltipPosition(
      { left: 970, top: 20, width: 24, height: 24 },
      tip,
      viewport,
      "bottom",
    );
    expect(p.left + tip.width).toBeLessThanOrEqual(viewport.width - TOOLTIP_EDGE);
    const q = computeTooltipPosition(
      { left: 0, top: 20, width: 24, height: 24 },
      tip,
      viewport,
      "bottom",
    );
    expect(q.left).toBe(TOOLTIP_EDGE);
  });

  it("stays inside a window smaller than the bubble", () => {
    const p = computeTooltipPosition(
      { left: 10, top: 10, width: 10, height: 10 },
      { width: 400, height: 300 },
      { width: 300, height: 200 },
      "bottom",
    );
    expect(p.left).toBe(TOOLTIP_EDGE);
    expect(p.top).toBe(TOOLTIP_EDGE);
  });
});

describe("readTooltipSpec", () => {
  const el = (attrs: Record<string, string>) => {
    const dataset: Record<string, string> = {};
    const camel = (k: string) =>
      k.replace(/^data-/, "").replace(/-(\w)/g, (_, c: string) => c.toUpperCase());
    for (const [k, v] of Object.entries(attrs)) if (k.startsWith("data-")) dataset[camel(k)] = v;
    return { dataset, title: attrs.title };
  };

  it("returns null without text", () => {
    expect(readTooltipSpec(el({}))).toBeNull();
    expect(readTooltipSpec(el({ "data-tooltip": "  " }))).toBeNull();
  });

  it("reads label, description, keys and placement", () => {
    expect(
      readTooltipSpec(
        el({
          "data-tooltip": "Overview",
          "data-tooltip-desc": "Counts and server status",
          "data-tooltip-keys": "Mod+1",
          "data-tooltip-placement": "right",
        }),
      ),
    ).toEqual({
      label: "Overview",
      description: "Counts and server status",
      keys: ["Mod", "1"],
      placement: "right",
    });
  });

  it("falls back to title and defaults to bottom", () => {
    expect(
      readTooltipSpec(el({ title: "Close", "data-tooltip-placement": "bogus" })),
    ).toMatchObject({
      label: "Close",
      placement: "bottom",
    });
  });
});

describe("tooltipKeyLabel", () => {
  it("maps Mod per platform", () => {
    expect(tooltipKeyLabel("Mod", true)).toBe("⌘");
    expect(tooltipKeyLabel("Mod", false)).toBe("Ctrl");
    expect(tooltipKeyLabel("F", false)).toBe("F");
  });
});
