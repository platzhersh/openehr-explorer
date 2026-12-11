import { describe, expect, it } from "vitest";
import { tokenizeCode } from "./code";

const types = (source: string, language: "python" | "javascript") =>
  tokenizeCode(source, language).map((line) =>
    line.tokens.filter((t) => t.type !== "space").map((t) => [t.type, t.text]),
  );

describe("tokenizeCode", () => {
  it("returns no lines for empty input", () => {
    expect(tokenizeCode("", "python")).toEqual([]);
  });

  it("highlights Python comments, keywords, strings and numbers", () => {
    expect(types('# note\nimport os\nx = os.environ["CDR_USER"] or 10', "python")).toEqual([
      [["comment", "# note"]],
      [
        ["keyword", "import"],
        ["text", "os"],
      ],
      [
        ["text", "x"],
        ["text", "="],
        ["text", "os.environ["],
        ["string", '"CDR_USER"'],
        ["text", "]"],
        ["keyword", "or"],
        ["number", "10"],
      ],
    ]);
  });

  it("keeps a # inside a Python string out of the comment", () => {
    expect(types("x = 'a # b'", "python")[0]).toContainEqual(["string", "'a # b'"]);
  });

  it("splits a triple-quoted Python string across lines", () => {
    const lines = tokenizeCode('q = """SELECT 1\nFROM EHR e"""', "python");
    expect(lines).toHaveLength(2);
    expect(lines[0].tokens[lines[0].tokens.length - 1]).toEqual({
      type: "string",
      text: '"""SELECT 1',
    });
    expect(lines[1].tokens[0]).toEqual({ type: "string", text: 'FROM EHR e"""' });
  });

  it("highlights JavaScript comments, keywords, strings and template literals", () => {
    expect(types("// hi\nconst a = `x ${y}`;", "javascript")).toEqual([
      [["comment", "// hi"]],
      [
        ["keyword", "const"],
        ["text", "a"],
        ["text", "="],
        ["string", "`x ${y}`"],
        ["text", ";"],
      ],
    ]);
  });

  it("does not treat # as a comment in JavaScript, or // as one in Python", () => {
    expect(types("a # b", "javascript")[0]).not.toContainEqual(["comment", "# b"]);
    expect(types("a // b", "python")[0]).not.toContainEqual(["comment", "// b"]);
  });

  it("handles escaped quotes and unterminated strings without hanging", () => {
    expect(types(String.raw`x = "a\"b"`, "python")[0]).toContainEqual([
      "string",
      String.raw`"a\"b"`,
    ]);
    expect(tokenizeCode('x = "oops\ny = 1', "python")).toHaveLength(2);
  });

  it("round-trips the source text exactly", () => {
    const source = '# a\nasync def main() -> None:\n    q = """x\ny"""  # tail\n';
    const joined = tokenizeCode(source, "python")
      .map((line) => line.tokens.map((t) => t.text).join(""))
      .join("\n");
    expect(joined).toBe(source);
  });
});

describe("tokenizeCode (aql)", () => {
  const types = (src: string) =>
    tokenizeCode(src, "aql")
      .flatMap((l) => l.tokens)
      .filter((t) => t.type !== "space")
      .map((t) => `${t.type}:${t.text}`);

  it("highlights keywords case-insensitively, strings, numbers and comments", () => {
    expect(types("select e FROM EHR e where x = 'a' LIMIT 10 -- note")).toEqual([
      "keyword:select",
      "text:e",
      "keyword:FROM",
      "keyword:EHR",
      "text:e",
      "keyword:where",
      "text:x",
      "text:=",
      "string:'a'",
      "keyword:LIMIT",
      "number:10",
      "comment:-- note",
    ]);
  });

  it("does not highlight keywords inside path predicates", () => {
    const tokens = types("o[openEHR-EHR-OBSERVATION.blood_pressure.v2] AS x");
    expect(tokens.filter((t) => t.startsWith("keyword:"))).toEqual(["keyword:AS"]);
  });

  it("leaves paths and archetype ids as plain text", () => {
    const tokens = types("c/uid/value[at0002]");
    expect(tokens.every((t) => t.startsWith("text:"))).toBe(true);
  });

  it("highlights block comments, aggregate functions and doubled-quote strings", () => {
    expect(types("SELECT COUNT(*) /* all\nrows */ FROM EHR e WHERE x = 'a''b'")).toEqual([
      "keyword:SELECT",
      "keyword:COUNT",
      "text:(*)",
      "comment:/* all",
      "comment:rows */",
      "keyword:FROM",
      "keyword:EHR",
      "text:e",
      "keyword:WHERE",
      "text:x",
      "text:=",
      "string:'a'",
      "string:'b'",
    ]);
  });

  it("round-trips the source text exactly", () => {
    const src = "SELECT e/ehr_id/value\n  FROM EHR e\n\nLIMIT 5";
    const out = tokenizeCode(src, "aql")
      .map((l) => l.tokens.map((t) => t.text).join(""))
      .join("\n");
    expect(out).toBe(src);
  });
});
