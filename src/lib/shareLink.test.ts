import { describe, expect, it, vi } from "vitest";
import {
  buildShareUrl,
  decodeSharedQuery,
  encodeSharedQuery,
  MAX_SHARED_AQL,
  payloadFromHash,
  SharedQueryTooLargeError,
} from "./shareLink";
import { tokenizeAql } from "./aqlHighlight";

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

describe("tokenizeAql", () => {
  it("classifies keywords, strings, paths, numbers and comments", () => {
    const kinds = Object.fromEntries(
      tokenizeAql("SELECT e/ehr_id/value FROM EHR e WHERE x = 'a''b' LIMIT 5 -- hi").map((t) => [
        t.text,
        t.kind,
      ]),
    );
    expect(kinds).toMatchObject({
      SELECT: "keyword",
      "e/ehr_id/value": "path",
      "'a''b'": "string",
      "5": "number",
      "-- hi": "comment",
    });
  });

  it("reproduces the input exactly", () => {
    const text = "SELECT a\n  FROM b /* c */ WHERE $p = 1";
    expect(
      tokenizeAql(text)
        .map((t) => t.text)
        .join(""),
    ).toBe(text);
  });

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
    expect(aql.length).toBe(MAX_SHARED_AQL);
    expect(await decodeSharedQuery(await encodeSharedQuery({ aql }))).toEqual({ aql });
  });
});
