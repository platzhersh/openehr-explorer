import { describe, expect, it, vi } from "vitest";
import {
  buildOpenQueryLink,
  buildShareUrl,
  decodeSharedQuery,
  encodeSharedQuery,
  MAX_SHARED_AQL,
  payloadFromHash,
  SharedQueryTooLargeError,
} from "./shareLink";

describe("shareLink", () => {
  const query = {
    aql: "SELECT e/ehr_id/value\nFROM EHR e\nWHERE e/x = 'Zürich ✓'",
    title: "Ehr ids",
    template: "vital_signs.v1",
  };

  it("round-trips a query, including non-ASCII text", async () => {
    expect(await decodeSharedQuery(await encodeSharedQuery(query))).toEqual(query);
  });

  it("builds a fragment URL that contains neither the plain query nor a server", async () => {
    const url = await buildShareUrl(query);
    expect(url.startsWith("https://openehr-explorer.dev/q#")).toBe(true);
    expect(url).not.toContain("SELECT");
    expect(await decodeSharedQuery(payloadFromHash(new URL(url).hash))).toEqual(query);
  });

  it("compresses repetitive queries", async () => {
    const aql = `SELECT ${"c/name/value, ".repeat(100)}c/uid/value FROM EHR e CONTAINS COMPOSITION c`;
    expect((await encodeSharedQuery({ aql })).length).toBeLessThan(aql.length / 2);
  });

  it("decodes the uncompressed fallback format", async () => {
    const json = btoa(JSON.stringify({ q: "SELECT 1" })).replace(/=+$/, "");
    expect(await decodeSharedQuery(`p.${json}`)).toEqual({ aql: "SELECT 1" });
  });

  it("rejects malformed payloads", async () => {
    for (const bad of ["", "x", "z.!!!", "p.e30", "q.e30", `p.${btoa('{"q":""}')}`]) {
      expect(await decodeSharedQuery(bad)).toBeNull();
    }
  });
});

describe("share links", () => {
  it("refuses to encode queries over the limit but accepts the boundary", async () => {
    const atLimit = "SELECT 1".padEnd(MAX_SHARED_AQL, " ");
    expect(await decodeSharedQuery(await encodeSharedQuery({ aql: atLimit }))).toEqual({
      aql: atLimit,
    });
    await expect(encodeSharedQuery({ aql: `${atLimit} ` })).rejects.toBeInstanceOf(
      SharedQueryTooLargeError,
    );
  });

  it("rejects a payload that inflates past the limit", async () => {
    const bomb = JSON.stringify({ q: "x".repeat(MAX_SHARED_AQL * 10) });
    const stream = new CompressionStream("deflate-raw");
    const writer = stream.writable.getWriter();
    void writer.write(new TextEncoder().encode(bomb));
    void writer.close();
    const bytes = new Uint8Array(await new Response(stream.readable).arrayBuffer());
    let bin = "";
    for (const b of bytes) bin += String.fromCodePoint(b);
    const b64 = btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    // Decoding must stop reading once the limit is passed, not buffer the whole output.
    const cancel = vi.spyOn(ReadableStreamDefaultReader.prototype, "cancel");
    try {
      expect(await decodeSharedQuery(`z.${b64}`)).toBeNull();
      expect(cancel).toHaveBeenCalled();
    } finally {
      cancel.mockRestore();
    }
  });

  it("round-trips a query whose JSON is far larger than the query", async () => {
    const aql = `SELECT 1 --${"\u0001".repeat(MAX_SHARED_AQL - 11)}`;
    expect(aql).toHaveLength(MAX_SHARED_AQL);
    expect(await decodeSharedQuery(await encodeSharedQuery({ aql }))).toEqual({ aql });
  });
});

describe("buildOpenQueryLink", () => {
  it("builds an open-query deep link that parses back to the same query", async () => {
    const { parseDeepLink } = await import("./deepLink");
    const link = buildOpenQueryLink(
      { aql: "SELECT e/ehr_id/value FROM EHR e WHERE e/x = 'a&b'", title: "T", template: "vs.v1" },
      "editor",
    );
    expect(link).toMatch(/^openehr-explorer:\/\/open-query\?/);
    const result = parseDeepLink(link!);
    expect(result).toEqual({
      ok: true,
      action: {
        kind: "open-query",
        aql: "SELECT e/ehr_id/value FROM EHR e WHERE e/x = 'a&b'",
        title: "T",
        template: "vs.v1",
        src: "editor",
      },
    });
  });

  it("returns null when the link would exceed what the app accepts", () => {
    expect(buildOpenQueryLink({ aql: "x".repeat(MAX_SHARED_AQL) }, "editor")).not.toBeNull();
    expect(buildOpenQueryLink({ aql: "é".repeat(MAX_SHARED_AQL) }, "editor")).toBeNull();
  });
});
