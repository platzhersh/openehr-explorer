import { describe, expect, it } from "vitest";
import { heardAboutProps, normalizeSource, MAX_OTHER_LENGTH } from "./attribution";

describe("normalizeSource", () => {
  it("passes known placements, buckets the rest", () => {
    expect(normalizeSource("badge")).toBe("badge");
    expect(normalizeSource("my-secret-campaign")).toBe("other");
    expect(normalizeSource(null)).toBe("none");
  });
});

describe("heardAboutProps", () => {
  it("returns nothing when no choice was made or it is unknown", () => {
    expect(heardAboutProps(null, "x")).toBeNull();
    expect(heardAboutProps("bogus", "x")).toBeNull();
  });
  it("drops free text for fixed choices", () => {
    expect(heardAboutProps("github", "ignored")).toEqual({ channel: "github" });
    expect(heardAboutProps("openehr_tools", "ignored")).toEqual({ channel: "openehr_tools" });
  });
  it("keeps trimmed, capped free text only for other", () => {
    expect(heardAboutProps("other", "  a   talk \n here ")).toEqual({
      channel: "other",
      other: "a talk here",
    });
    expect(heardAboutProps("other", "x".repeat(500))?.other).toHaveLength(MAX_OTHER_LENGTH);
    expect(heardAboutProps("other", "  ")).toEqual({ channel: "other" });
  });
});
