import { describe, expect, it } from "vitest";
import { filterChoices, filterCommands, paletteCommands, scoreText } from "./commandPalette";
import { navItems } from "./navShortcuts";

const ids = (q: string) => filterCommands(q).map((c) => c.id);

describe("commandPalette", () => {
  it("lists everything for an empty query", () => {
    expect(filterCommands("  ")).toHaveLength(paletteCommands.length);
  });

  it("has a Go-to command for every sidebar tab and settings", () => {
    for (const item of navItems) expect(ids("")).toContain(`go:${item.path}`);
    expect(ids("")).toContain("go:/settings");
  });

  it("finds the AQL runner by typing aql", () => {
    expect(ids("aql")[0]).toBe("go:/aql");
  });

  it("finds Search EHRs by typing search", () => {
    expect(ids("search")[0]).toBe("ehr:search");
  });

  it("matches multiple words in any order", () => {
    expect(ids("ehr search")[0]).toBe("ehr:search");
    expect(ids("search ehr")[0]).toBe("ehr:search");
  });

  it("returns nothing for gibberish", () => {
    expect(ids("zzzqx")).toEqual([]);
  });

  it("ranks prefix above word-start above subsequence", () => {
    expect(scoreText("go", "Go to AQL")!).toBeGreaterThan(scoreText("aql", "Go to AQL")!);
    expect(scoreText("aql", "Go to AQL")!).toBeGreaterThan(scoreText("gql", "Go to AQL")!);
    expect(scoreText("xyz", "Go to AQL")).toBeNull();
  });

  it("builds search targets with the term as a query param", () => {
    const search = paletteCommands.find((c) => c.id === "ehr:search")!;
    expect(search.to!(" subject:abc ")).toEqual({
      path: "/ehrs",
      query: { search: "subject:abc" },
    });
    expect(search.to!("")).toEqual({ path: "/ehrs", query: { search: "" } });
  });

  it("encodes ids in open-by-id targets", () => {
    const open = paletteCommands.find((c) => c.id === "ehr:open")!;
    expect(open.to!(" a/b ")).toBe("/ehrs/a%2Fb");
  });

  it("finds Run saved query and Switch server", () => {
    expect(ids("saved")[0]).toBe("query:run");
    expect(ids("switch")[0]).toBe("server:switch");
    expect(ids("server")).toContain("server:switch");
  });

  it("filters choices by label, then detail", () => {
    const choices = [
      { id: "1", label: "Local EHRBase", detail: "http://localhost:8080" },
      { id: "2", label: "Sandbox", detail: "https://sandbox.example.org" },
    ];
    expect(filterChoices("", choices)).toHaveLength(2);
    expect(filterChoices("sand", choices).map((c) => c.id)).toEqual(["2"]);
    expect(filterChoices("localhost", choices).map((c) => c.id)).toEqual(["1"]);
    expect(filterChoices("zzz", choices)).toEqual([]);
  });

  it("finds the app and inspector commands", () => {
    expect(ids("docs")[0]).toBe("app:docs");
    expect(ids("guides")[0]).toBe("app:guides");
    expect(ids("update")[0]).toBe("app:update");
    expect(ids("what")[0]).toBe("app:whats-new");
    expect(ids("changelog")[0]).toBe("app:whats-new");
    expect(ids("inspector")).toEqual(
      expect.arrayContaining(["inspector:toggle", "inspector:clear"]),
    );
    expect(ids("clear")[0]).toBe("inspector:clear");
  });

  it("gives every command a target or an action", () => {
    for (const cmd of paletteCommands) expect(cmd.to ?? cmd.action).toBeDefined();
  });

  it("sends the update check to settings", () => {
    const update = paletteCommands.find((c) => c.id === "app:update")!;
    expect(update.to!("")).toEqual({ path: "/settings", query: { checkUpdates: "1" } });
  });

  it("finds the server and tour commands", () => {
    expect(ids("add server")[0]).toBe("server:add");
    expect(ids("test connection")[0]).toBe("server:test");
    expect(ids("tour")[0]).toBe("tour:start");
    expect(ids("new composition")[0]).toBe("composition:new");
  });

  it("hands the server commands off to the servers page", () => {
    const get = (id: string) => paletteCommands.find((c) => c.id === id)!;
    expect(get("server:add").to!("")).toEqual({ path: "/servers", query: { new: "1" } });
    expect(get("server:test").to!("")).toEqual({ path: "/servers", query: { test: "1" } });
  });

  it("opens a composition from an EHR ID and a composition UID", () => {
    const open = paletteCommands.find((c) => c.id === "composition:open")!;
    expect(open.to!("  e1   c1::srv::1 ")).toBe("/ehrs/e1/compositions/c1%3A%3Asrv%3A%3A1");
    expect(open.to!("e1")).toBe("/ehrs/e1");
  });

  it("composes from a template by its ID", () => {
    const compose = paletteCommands.find((c) => c.id === "composition:new")!;
    expect(compose.to!("Vital Signs/1")).toBe("/compose/Vital%20Signs%2F1");
  });
});

describe("keyboard shortcuts command", () => {
  it("is found by keyboard and shortcuts, and opens the list without navigating", () => {
    expect(ids("keyboard")[0]).toBe("app:shortcuts");
    expect(ids("shortcuts")[0]).toBe("app:shortcuts");
    const command = paletteCommands.find((c) => c.id === "app:shortcuts")!;
    expect(command.action).toBe("show-shortcuts");
    expect(command.to).toBeUndefined();
    expect(command.shortcutBare).toBe(true);
  });
});
