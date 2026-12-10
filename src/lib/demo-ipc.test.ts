// CI gate for the web demo (OEH-182): every Tauri command the app invokes
// must have a demo mock or be explicitly listed as desktop-only, so a new
// `invoke("foo")` can't silently break /try.
import { describe, expect, it } from "vitest";
import { DEMO_COMMANDS, DESKTOP_ONLY_COMMANDS } from "./demo-ipc";
import { DEMO_AQL_EXAMPLES } from "./demo-fixtures";
import { DEFAULT_AQL_QUERY } from "../stores/query";

const sources = import.meta.glob(
  ["../**/*.ts", "../**/*.vue", "!../**/*.test.ts", "!../**/*.stories.ts", "!../lib/demo-ipc.ts"],
  {
    query: "?raw",
    import: "default",
    eager: true,
  },
) as Record<string, string>;

function invokedCommands(): string[] {
  const names = new Set<string>();
  const re = /invoke(?:<[^(]*?>)?\(\s*"([a-z_]+)"/g;
  for (const text of Object.values(sources)) {
    for (const m of text.matchAll(re)) names.add(m[1]);
  }
  return [...names].sort();
}

describe("web demo IPC coverage", () => {
  it("finds the app's invoke() calls", () => {
    expect(invokedCommands().length).toBeGreaterThan(40);
  });

  it("mocks or lists as desktop-only every invoke() command", () => {
    const missing = invokedCommands().filter(
      (c) => !(c in DEMO_COMMANDS) && !(c in DESKTOP_ONLY_COMMANDS),
    );
    expect(missing).toEqual([]);
  });

  it("has no command that is both mocked and desktop-only", () => {
    expect(Object.keys(DEMO_COMMANDS).filter((c) => c in DESKTOP_ONLY_COMMANDS)).toEqual([]);
  });

  it("records a result for the app's default AQL query", () => {
    expect(DEMO_AQL_EXAMPLES.some((e) => e.query === DEFAULT_AQL_QUERY)).toBe(true);
  });
});
