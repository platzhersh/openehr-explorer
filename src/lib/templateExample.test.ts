import { describe, expect, it } from "vitest";
import {
  DEFAULT_EXAMPLE_OPTIONS,
  clampToSupport,
  countLines,
  exampleSupport,
  loadExampleOptions,
  prettyJson,
  saveExampleOptions,
} from "./templateExample";

function memoryStorage(): Storage {
  const data = new Map<string, string>();
  return {
    getItem: (k) => data.get(k) ?? null,
    setItem: (k, v) => void data.set(k, v),
  } as Storage;
}

describe("example options", () => {
  it("defaults to what the composition form has always asked for", () => {
    expect(loadExampleOptions("s1", memoryStorage())).toEqual(DEFAULT_EXAMPLE_OPTIONS);
  });

  it("remembers options per server profile", () => {
    const storage = memoryStorage();
    saveExampleOptions("a", { format: "XML", type: "output", detailLevel: "complete" }, storage);
    expect(loadExampleOptions("a", storage).format).toBe("XML");
    expect(loadExampleOptions("b", storage)).toEqual(DEFAULT_EXAMPLE_OPTIONS);
  });

  it("ignores stale or corrupt saved values", () => {
    const storage = memoryStorage();
    storage.setItem("template_example_options_a", '{"format":"YAML","type":"output"}');
    expect(loadExampleOptions("a", storage)).toEqual({
      ...DEFAULT_EXAMPLE_OPTIONS,
      type: "output",
    });
    storage.setItem("template_example_options_a", "not json");
    expect(loadExampleOptions("a", storage)).toEqual(DEFAULT_EXAMPLE_OPTIONS);
  });
});

describe("server support", () => {
  it("offers everything except on Better", () => {
    for (const t of ["ehrbase", "ferro_ehr", "generic"] as const) {
      const s = exampleSupport(t);
      expect(s.formats).toHaveLength(4);
      expect(s.detailLevel).toBe(true);
      expect(s.note).toBeNull();
    }
    const better = exampleSupport("better_platform");
    expect(better.detailLevel).toBe(false);
    expect(better.note).not.toBeNull();
    expect(better.formats).not.toContain("XML");
  });

  it("moves an unsupported saved format to a supported one", () => {
    const better = exampleSupport("better_platform");
    expect(clampToSupport({ ...DEFAULT_EXAMPLE_OPTIONS, format: "XML" }, better).format).toBe(
      "FLAT",
    );
    expect(clampToSupport(DEFAULT_EXAMPLE_OPTIONS, better)).toBe(DEFAULT_EXAMPLE_OPTIONS);
  });
});

describe("body helpers", () => {
  it("counts lines", () => {
    expect(countLines("")).toBe(0);
    expect(countLines("a\nb\nc")).toBe(3);
  });

  it("pretty-prints JSON and leaves other text alone", () => {
    expect(prettyJson('{"a":1}')).toBe('{\n  "a": 1\n}');
    expect(prettyJson("<x/>")).toBe("<x/>");
  });
});
