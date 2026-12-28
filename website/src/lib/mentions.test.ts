import { describe, expect, it } from "vitest";
import { sortMentions, type Mention } from "./mentions";

const names = (l: Mention[]) => l.map((m) => m.name);

describe("sortMentions", () => {
  it("puts newest dated first and placeholders last", () => {
    const out = sortMentions([
      { name: "soon" },
      { name: "old", url: "https://a", date: "2026-01-01" },
      { name: "new", url: "https://b", date: "2026-06-01" },
    ]);
    expect(names(out)).toEqual(["new", "old", "soon"]);
  });

  it("keeps array order for undated linked entries", () => {
    const out = sortMentions([
      { name: "a", url: "https://a" },
      { name: "b", url: "https://b" },
    ]);
    expect(names(out)).toEqual(["a", "b"]);
  });
});
