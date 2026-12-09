import { describe, expect, it } from "vitest";
import { generateSnippet, SNIPPET_LANGUAGES, type SnippetRequest } from "./snippets";

const aql: SnippetRequest = {
  method: "POST",
  url: "http://localhost:8080/ehrbase/rest/openehr/v1/query/aql",
  request_headers: {
    authorization: "Basic [REDACTED]",
    "content-type": "application/json",
    accept: "application/json",
  },
  request_body: JSON.stringify({ q: "SELECT e/ehr_id/value\nFROM EHR e\nWHERE e/x = 'it''s'" }),
};

const upload: SnippetRequest = {
  method: "POST",
  url: "https://cdr.example.org/openehr/v1/definition/template/adl1.4",
  request_headers: { authorization: "Bearer [REDACTED]", "content-type": "application/xml" },
  request_body: "<template>\n  <a/>\n</template>",
};

const plain = { attribution: false };

describe("generateSnippet", () => {
  it("starts with one attribution comment unless turned off", () => {
    for (const { id } of SNIPPET_LANGUAGES) {
      const marker = id === "fetch" ? "//" : "#";
      const on = generateSnippet(id, aql, { attribution: true });
      expect(on.split("\n")[0]).toBe(
        `${marker} generated with openEHR Explorer – openehr-explorer.dev`,
      );
      expect(generateSnippet(id, aql, plain)).not.toContain("openehr-explorer.dev");
    }
  });

  it("never emits the redaction marker, only placeholders", () => {
    for (const { id } of SNIPPET_LANGUAGES) {
      for (const request of [aql, upload]) {
        const code = generateSnippet(id, request, plain);
        expect(code).not.toContain("REDACTED");
        expect(code).toContain("CDR_");
      }
    }
  });

  it("curl uses -u for basic auth and escapes quotes in the body", () => {
    const code = generateSnippet("curl", aql, plain);
    expect(code).toContain('-u "$CDR_USER:$CDR_PASSWORD"');
    expect(code).toContain("'\\''it'\\'''\\''s'\\''");
  });

  it("oehrpy uses client.query for AQL and keeps the query text intact", () => {
    const code = generateSnippet("oehrpy", aql, plain);
    expect(code).toContain('"http://localhost:8080/ehrbase",');
    expect(code).toContain('aql = """SELECT e/ehr_id/value\nFROM EHR e\n');
    expect(code).toContain("await client.query(aql)");
  });

  it("oehrpy uses the FLAT helpers for compositions", () => {
    const code = generateSnippet(
      "oehrpy",
      {
        method: "GET",
        url: "http://localhost:8080/rest/openehr/v1/ehr/e1/composition/c1?format=FLAT",
        request_headers: {},
        request_body: null,
      },
      plain,
    );
    expect(code).toContain("from oehrpy.client import CompositionFormat, EHRBaseClient");
    expect(code).toContain("format=CompositionFormat.FLAT");
    expect(code).not.toContain("import os");
  });

  it("oehrpy falls back to a raw request outside /rest/openehr/v1", () => {
    const code = generateSnippet("oehrpy", upload, plain);
    expect(code).toContain('"https://cdr.example.org",');
    expect(code).toContain('"/openehr/v1/definition/template/adl1.4",');
    expect(code).toContain("client.client.request(");
  });

  it("requests sends JSON bodies as Python literals", () => {
    const code = generateSnippet(
      "requests",
      { ...aql, request_body: '{"q":"x","flag":true,"none":null,"n":[1]}' },
      plain,
    );
    expect(code).toContain('"flag": True');
    expect(code).toContain('"none": None');
    expect(code).toContain("json=payload");
  });

  it("fetch sends non-JSON bodies as a string", () => {
    const code = generateSnippet("fetch", upload, plain);
    expect(code).toContain('body: "<template>\\n  <a/>\\n</template>",');
  });
});
