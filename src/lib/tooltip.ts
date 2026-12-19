// Pure logic behind the app-wide tooltip (see AppTooltip.vue, ADR-0040): which text an
// element asks for, and where the bubble goes so it is never cut off by the window.

export type TooltipPlacement = "top" | "bottom" | "left" | "right";

export interface TooltipSpec {
  /** Short label — what the control is or does. */
  label: string;
  /** Optional second line: where it leads / what happens. */
  description?: string;
  /** Optional shortcut, `+`-separated; `Mod` stands for Cmd (macOS) / Ctrl. */
  keys?: string[];
  placement: TooltipPlacement;
}

/** Hover delay before the first tooltip appears (ms): long enough not to flicker while
 *  the pointer crosses the UI, short enough that a resting pointer gets help. */
export const TOOLTIP_DELAY_MS = 500;
/** While a tooltip is showing (or just was), the next one appears after this much only. */
export const TOOLTIP_WARM_DELAY_MS = 80;
/** How long after hiding the "warm" (short-delay) state lasts. */
export const TOOLTIP_WARM_WINDOW_MS = 400;
/** Gap between the anchor and the bubble, and minimum distance to the window edge. */
export const TOOLTIP_GAP = 8;
export const TOOLTIP_EDGE = 8;

const PLACEMENTS: ReadonlySet<string> = new Set(["top", "bottom", "left", "right"]);

/** The slice of an HTMLElement the reader needs (keeps it testable without a DOM). */
export interface TooltipSource {
  dataset: Record<string, string | undefined>;
  title?: string;
}

/** Reads the tooltip attributes of an element; null when it has no text.
 *  `title` is honoured as a fallback so a stray native tooltip still ends up styled. */
export function readTooltipSpec(el: TooltipSource): TooltipSpec | null {
  const { tooltip, tooltipDesc, tooltipKeys, tooltipPlacement } = el.dataset;
  const label = (tooltip || el.title || "").trim();
  if (!label) return null;
  const keys = tooltipKeys
    ?.split("+")
    .map((k) => k.trim())
    .filter(Boolean);
  return {
    label,
    description: tooltipDesc?.trim() || undefined,
    keys: keys?.length ? keys : undefined,
    placement:
      tooltipPlacement && PLACEMENTS.has(tooltipPlacement)
        ? (tooltipPlacement as TooltipPlacement)
        : "bottom",
  };
}

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface TooltipPosition {
  left: number;
  top: number;
  placement: TooltipPlacement;
}

const OPPOSITE: Record<TooltipPlacement, TooltipPlacement> = {
  top: "bottom",
  bottom: "top",
  left: "right",
  right: "left",
};

function place(
  anchor: Box,
  tip: { width: number; height: number },
  placement: TooltipPlacement,
): { left: number; top: number } {
  switch (placement) {
    case "top":
      return {
        left: anchor.left + anchor.width / 2 - tip.width / 2,
        top: anchor.top - tip.height - TOOLTIP_GAP,
      };
    case "bottom":
      return {
        left: anchor.left + anchor.width / 2 - tip.width / 2,
        top: anchor.top + anchor.height + TOOLTIP_GAP,
      };
    case "left":
      return {
        left: anchor.left - tip.width - TOOLTIP_GAP,
        top: anchor.top + anchor.height / 2 - tip.height / 2,
      };
    case "right":
      return {
        left: anchor.left + anchor.width + TOOLTIP_GAP,
        top: anchor.top + anchor.height / 2 - tip.height / 2,
      };
  }
}

function fits(
  pos: { left: number; top: number },
  tip: { width: number; height: number },
  placement: TooltipPlacement,
  viewport: { width: number; height: number },
): boolean {
  // Only the axis the bubble extends along matters: the cross axis is clamped afterwards.
  if (placement === "top") return pos.top >= TOOLTIP_EDGE;
  if (placement === "bottom") return pos.top + tip.height <= viewport.height - TOOLTIP_EDGE;
  if (placement === "left") return pos.left >= TOOLTIP_EDGE;
  return pos.left + tip.width <= viewport.width - TOOLTIP_EDGE;
}

const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(v, max));

/**
 * Viewport coordinates for a bubble: the preferred side if it fits, otherwise the opposite
 * side, otherwise whichever side has the most room; then clamped so every edge stays
 * `TOOLTIP_EDGE` px inside the window. Because the bubble is `position: fixed`, it never
 * adds to the scrollable overflow of any container.
 */
export function computeTooltipPosition(
  anchor: Box,
  tip: { width: number; height: number },
  viewport: { width: number; height: number },
  preferred: TooltipPlacement,
): TooltipPosition {
  let placement = preferred;
  let pos = place(anchor, tip, placement);
  if (!fits(pos, tip, placement, viewport)) {
    const flipped = OPPOSITE[preferred];
    const flippedPos = place(anchor, tip, flipped);
    if (fits(flippedPos, tip, flipped, viewport)) {
      placement = flipped;
      pos = flippedPos;
    }
    // Neither fits: keep the preferred side; the clamp below keeps it on screen.
  }
  return {
    placement,
    left: clamp(
      pos.left,
      TOOLTIP_EDGE,
      Math.max(TOOLTIP_EDGE, viewport.width - tip.width - TOOLTIP_EDGE),
    ),
    top: clamp(
      pos.top,
      TOOLTIP_EDGE,
      Math.max(TOOLTIP_EDGE, viewport.height - tip.height - TOOLTIP_EDGE),
    ),
  };
}

/** Display text for one key of a `data-tooltip-keys` value. */
export function tooltipKeyLabel(key: string, mac: boolean): string {
  if (key === "Mod") return mac ? "⌘" : "Ctrl";
  if (key === "Shift") return mac ? "⇧" : "Shift";
  if (key === "Alt") return mac ? "⌥" : "Alt";
  return key;
}

/** Shortcut string for the tooltip attribute, e.g. `tooltipKeys("Mod", "1")` → "Mod+1". */
export function tooltipKeys(...keys: string[]): string {
  return keys.join("+");
}
