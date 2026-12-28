import { describe, expect, it } from "vitest";
import {
  buildDeepLink,
  parseCollection,
  parseDeepLink,
  resolveCollectionUrl,
  serializeCollection,
  MAX_AQL_LENGTH,
} from "./deepLink";

const ok = (url: string) => {
  const r = parseDeepLink(url);
  if (!r.ok) throw new Error(r.error);
  return r.action;
};

describe("parseDeepLink", () => {
  it("parses open-query", () => {
    const link = buildDeepLink("open-query", {
      aql: "SELECT e FROM EHR e\nLIMIT 5",
      title: "Five EHRs",
      template: "vital_signs.v1",
      src: "Badge",
    });
    expect(ok(link)).toEqual({
      kind: "open-query",
      aql: "SELECT e FROM EHR e\nLIMIT 5",
      title: "Five EHRs",
      template: "vital_signs.v1",
      src: "badge",
    });
  });

  it("parses add-sandbox by preset id only", () => {
    expect(ok("openehr-explorer://add-sandbox?preset=ferroehr_public&src=Docs")).toEqual({
      kind: "add-sandbox",
      presetId: "ferroehr_public",
      src: "docs",
    });
    expect(parseDeepLink("openehr-explorer://add-sandbox?preset=nope").ok).toBe(false);
    expect(parseDeepLink("openehr-explorer://add-sandbox").ok).toBe(false);
    // A link can't point a preset at another URL or carry credentials.
    const extra = ok(
      "openehr-explorer://add-sandbox?preset=ehrbase_public&url=https://evil.example",
    );
    expect(extra).toEqual({ kind: "add-sandbox", presetId: "ehrbase_public", src: null });
    expect(
      parseDeepLink("openehr-explorer://add-sandbox?preset=ehrbase_public&password=x").ok,
    ).toBe(false);
  });

  it("rejects an empty or oversized query", () => {
    expect(parseDeepLink("openehr-explorer://open-query?aql=%20").ok).toBe(false);
    const big = `openehr-explorer://open-query?aql=${"x".repeat(MAX_AQL_LENGTH + 1)}`;
    expect(parseDeepLink(big).ok).toBe(false);
  });

  it("parses add-server and normalises the URL", () => {
    expect(
      ok(
        "openehr-explorer://add-server?url=https://cdr.example.org/ehrbase/&type=ehrbase&prefix=/rest/openehr/v1",
      ),
    ).toEqual({
      kind: "add-server",
      name: "cdr.example.org",
      baseUrl: "https://cdr.example.org/ehrbase",
      serverType: "ehrbase",
      apiPathPrefix: "/rest/openehr/v1",
      src: null,
    });
  });

  it("refuses credentials in any form", () => {
    for (const bad of [
      "openehr-explorer://add-server?url=https://a.b&password=x",
      "openehr-explorer://add-server?url=https://a.b&token=x",
      "openehr-explorer://add-server?url=https://user:pw@a.b",
    ]) {
      expect(parseDeepLink(bad).ok).toBe(false);
    }
  });

  it("refuses non-http servers, unknown types and odd prefixes", () => {
    expect(parseDeepLink("openehr-explorer://add-server?url=file:///etc/passwd").ok).toBe(false);
    expect(parseDeepLink("openehr-explorer://add-server?url=javascript:alert(1)").ok).toBe(false);
    expect(parseDeepLink("openehr-explorer://add-server?url=https://a.b&type=evil").ok).toBe(false);
    expect(parseDeepLink("openehr-explorer://add-server?url=https://a.b&prefix=/../x").ok).toBe(
      false,
    );
    expect(parseDeepLink("openehr-explorer://add-server?url=https://a.b&prefix=/x%3Fy").ok).toBe(
      false,
    );
  });

  it("requires https for collections", () => {
    expect(parseDeepLink("openehr-explorer://open-collection?url=http://a.b/c.json").ok).toBe(
      false,
    );
    expect(ok("openehr-explorer://open-collection?url=https://github.com/o/r").kind).toBe(
      "open-collection",
    );
  });

  it("drops unknown src values instead of failing", () => {
    expect(
      ok("openehr-explorer://open-collection?url=https://github.com/o/r&src=%3Cscript%3E"),
    ).toMatchObject({ src: null });
  });

  it("rejects other schemes and unknown actions", () => {
    expect(parseDeepLink("https://example.org").ok).toBe(false);
    expect(parseDeepLink("openehr-explorer://nuke?x=1").ok).toBe(false);
  });
});

describe("resolveCollectionUrl", () => {
  it("maps GitHub repos to the raw collection file", () => {
    expect(resolveCollectionUrl("https://github.com/o/r")).toBe(
      "https://raw.githubusercontent.com/o/r/HEAD/openehr-explorer.json",
    );
    expect(resolveCollectionUrl("https://github.com/o/r.git/tree/dev")).toBe(
      "https://raw.githubusercontent.com/o/r/dev/openehr-explorer.json",
    );
  });
  it("supports folders and files in a repo", () => {
    expect(resolveCollectionUrl("https://github.com/o/r/tree/main/examples/team")).toBe(
      "https://raw.githubusercontent.com/o/r/main/examples/team/openehr-explorer.json",
    );
    expect(resolveCollectionUrl("https://github.com/o/r/blob/main/q/my.json")).toBe(
      "https://raw.githubusercontent.com/o/r/main/q/my.json",
    );
    expect(resolveCollectionUrl("https://github.com/o/r/tree/main/a%20b")).toBe(
      "https://raw.githubusercontent.com/o/r/main/a%20b/openehr-explorer.json",
    );
    expect(resolveCollectionUrl("https://github.com/o/r/tree/main/a%2Fb")).toBeNull();
    // Literal + @ = are valid in refs and folder names.
    expect(resolveCollectionUrl("https://github.com/o/r/tree/feature+x/a@b=c")).toBe(
      "https://raw.githubusercontent.com/o/r/feature+x/a@b=c/openehr-explorer.json",
    );
    expect(resolveCollectionUrl("https://github.com/o/r/tree/main/a%5Cb")).toBeNull();
    expect(resolveCollectionUrl("https://github.com/o/r/tree/main/a%zz")).toBeNull();
  });
  it("passes other https URLs through and refuses http", () => {
    expect(resolveCollectionUrl("https://example.org/c.json")).toBe("https://example.org/c.json");
    expect(resolveCollectionUrl("http://example.org/c.json")).toBeNull();
  });
});

describe("serializeCollection", () => {
  it("round-trips through parseCollection and holds no server or ids", () => {
    const text = serializeCollection("Team", [{ name: "a", query: "SELECT 1" }]);
    expect(parseCollection(text)).toEqual({
      name: "Team",
      queries: [{ name: "a", query: "SELECT 1" }],
    });
    expect(text).not.toContain("server");
  });
});

describe("parseCollection", () => {
  it("accepts a valid collection", () => {
    expect(parseCollection('{"name":"Team","queries":[{"name":"a","query":"SELECT 1"}]}')).toEqual({
      name: "Team",
      queries: [{ name: "a", query: "SELECT 1" }],
    });
  });
  it("rejects malformed input", () => {
    for (const bad of ["nope", "[]", '{"queries":[]}', '{"queries":[{"name":"a"}]}']) {
      expect(parseCollection(bad)).toBeNull();
    }
  });
  it("judges a query name after cleaning it", () => {
    const named = (name: string) =>
      parseCollection(JSON.stringify({ queries: [{ name, query: "SELECT 1" }] }));
    // Only control characters, or spaces that push the text past the length limit.
    expect(named("\u0000")).toBeNull();
    expect(named(`${" ".repeat(150)}late`)).toBeNull();
    expect(named("ok")?.queries[0]?.name).toBe("ok");
  });
});

describe("credential parameter names", () => {
  it("are rejected regardless of case", () => {
    expect(parseDeepLink("openehr-explorer://open-query?aql=SELECT+1&Password=x").ok).toBe(false);
    expect(parseDeepLink("openehr-explorer://open-query?aql=SELECT+1&TOKEN=x").ok).toBe(false);
  });
});

describe("credential-like parameter names", () => {
  it("catches common variants, not just exact names", () => {
    for (const name of [
      "access_token",
      "api_key",
      "API-Key",
      "authorization",
      "client_secret",
      "pwd",
    ]) {
      const link = `openehr-explorer://open-query?aql=SELECT+1&${name}=x`;
      expect(parseDeepLink(link).ok, name).toBe(false);
    }
  });
  it("leaves the supported parameters alone", () => {
    const link =
      "openehr-explorer://open-query?aql=SELECT+1&title=T&template=Vital+Signs&src=badge";
    expect(parseDeepLink(link).ok).toBe(true);
  });
  it("rejects credentials inside a collection url's query", () => {
    const inner = encodeURIComponent("https://example.org/c.json?access_token=abc");
    expect(parseDeepLink(`openehr-explorer://open-collection?url=${inner}`).ok).toBe(false);
  });
});

describe("invisible characters", () => {
  it("are stripped from query text and titles", () => {
    const aql = [
      "SELECT",
      String.fromCharCode(0x200b),
      " 1",
      String.fromCharCode(0x202e),
      " FROM EHR e",
    ].join("");
    const title = ["A", String.fromCharCode(0x2066), "B", String.fromCharCode(0xfeff)].join("");
    const link = `openehr-explorer://open-query?aql=${encodeURIComponent(aql)}&title=${encodeURIComponent(title)}`;
    const r = parseDeepLink(link);
    expect(r.ok && r.action.kind === "open-query" && r.action.aql).toBe("SELECT 1 FROM EHR e");
    expect(r.ok && r.action.kind === "open-query" && r.action.title).toBe("AB");
  });
});

describe("url guards", () => {
  it("refuses an add-server url with a query or a fragment", () => {
    for (const url of ["https://a.example/?x=1", "https://a.example/#f"]) {
      const link = `openehr-explorer://add-server?url=${encodeURIComponent(url)}`;
      expect(parseDeepLink(link).ok, url).toBe(false);
    }
  });
  it("refuses credentials in an open-collection url", () => {
    const link = "openehr-explorer://open-collection?url=https://user:pw@example.org/c.json";
    expect(parseDeepLink(link).ok).toBe(false);
  });
});

describe("parseCollection query cleaning", () => {
  it("strips invisible characters from query text", () => {
    const query = ["SELECT", String.fromCharCode(0x200b), " 1", String.fromCharCode(0x202e)].join(
      "",
    );
    const c = parseCollection(JSON.stringify({ queries: [{ name: "a", query }] }));
    expect(c?.queries[0].query).toBe("SELECT 1");
  });
  it("rejects a query that is empty once cleaned", () => {
    const query = String.fromCharCode(0x200b, 0x200b);
    expect(parseCollection(JSON.stringify({ queries: [{ name: "a", query }] }))).toBeNull();
  });
});
