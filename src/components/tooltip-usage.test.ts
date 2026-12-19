import { describe, expect, it } from "vitest";

// Guards ADR-0040: tooltips come from the shared <AppTooltip> via `data-tooltip`, never from the
// native `title` attribute (unstyled, slow, ignores our placement rules) or hand-rolled CSS chips.
const sources = import.meta.glob("../**/*.vue", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

const OPENING_TAG = /<([a-z][a-z0-9-]*)(?=[\s/>])((?:[^>"']|"[^"]*"|'[^']*')*)>/g;

describe("tooltip usage", () => {
  it("uses no native title attribute on HTML elements", () => {
    const offenders: string[] = [];
    for (const [file, src] of Object.entries(sources)) {
      const template = src.slice(
        src.indexOf("<template"),
        src.indexOf("<style") > 0 ? src.indexOf("<style") : undefined,
      );
      for (const m of template.matchAll(OPENING_TAG)) {
        if (
          /\s:?title\s*=/.test(m[2] ?? "") &&
          m[1] !== "svg" &&
          (m[1] === "router-link" || !m[1]?.includes("-"))
        )
          offenders.push(`${file}: <${m[1]}>`);
      }
    }
    expect(offenders).toEqual([]);
  });

  it("has no per-component CSS tooltip chips", () => {
    const offenders = Object.entries(sources)
      .filter(
        ([file, src]) =>
          !file.endsWith("AppTooltip.vue") &&
          /\.[\w-]*tooltip[\w-]*\s*[{,:]/.test(
            src.slice(src.indexOf("<style") >>> 0 || src.length),
          ),
      )
      .map(([file]) => file)
      // The feature tour card is a dialog, not a hover tooltip.
      .filter((file) => !file.endsWith("FeatureTourOverlay.vue"));
    expect(offenders).toEqual([]);
  });
});
