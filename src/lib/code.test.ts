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
