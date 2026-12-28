// Minimal Python / JavaScript tokenizer used by CodeViewer.vue for the
// "Copy as code" snippets in the Request Inspector (OEH-177). Same approach as
// lib/bash.ts: walk the text once into typed tokens, then render them as plain
// Vue interpolation (no `v-html`). It is a scanner, not a regex pile, and not a
// full grammar: it only has to colour what src/lib/snippets.ts generates.

export type CodeLanguage = "python" | "javascript" | "aql";

export type CodeTokenType = "keyword" | "string" | "comment" | "number" | "text" | "space";

export interface CodeToken {
  type: CodeTokenType;
  text: string;
}

export interface CodeLine {
  tokens: CodeToken[];
}

const PYTHON_KEYWORDS = new Set([
  "and",
  "as",
  "async",
  "await",
  "class",
  "def",
  "else",
  "except",
  "False",
  "finally",
  "for",
  "from",
  "if",
  "import",
  "in",
  "is",
  "None",
  "not",
  "or",
  "raise",
  "return",
  "True",
  "try",
  "while",
  "with",
]);

const JAVASCRIPT_KEYWORDS = new Set([
  "async",
  "await",
  "catch",
  "class",
  "const",
  "else",
  "false",
  "finally",
  "for",
  "function",
  "if",
  "import",
  "let",
  "new",
  "null",
  "return",
  "throw",
  "true",
  "try",
  "undefined",
  "var",
  "while",
]);

// AQL keywords are case-insensitive; stored upper-case and compared upper-cased.
const AQL_KEYWORD_SET = new Set([
  "SELECT",
  "FROM",
  "WHERE",
  "CONTAINS",
  "AND",
  "OR",
  "NOT",
  "ORDER",
  "BY",
  "ASC",
  "DESC",
  "ASCENDING",
  "DESCENDING",
  "LIMIT",
  "OFFSET",
  "DISTINCT",
  "TOP",
  "AS",
  "MATCHES",
  "EXISTS",
  "LIKE",
  "IN",
  "IS",
  "NULL",
  "TRUE",
  "FALSE",
  "GROUP",
  "HAVING",
  "EHR",
  "VERSION",
  "COMPOSITION",
  "OBSERVATION",
  "EVALUATION",
  "INSTRUCTION",
  "ACTION",
  "ADMIN_ENTRY",
  "SECTION",
  "CLUSTER",
  "ELEMENT",
  "BETWEEN",
  "COUNT",
  "MIN",
  "MAX",
  "SUM",
  "AVG",
  "FORWARD",
  "BACKWARD",
  "VERSION_CONTAINER",
  "EHR_STATUS",
  "EVENT_CONTEXT",
]);

const KEYWORDS: Record<CodeLanguage, Set<string>> = {
  python: PYTHON_KEYWORDS,
  javascript: JAVASCRIPT_KEYWORDS,
  aql: AQL_KEYWORD_SET,
};

const isDigit = (c: string) => c >= "0" && c <= "9";
const isIdentStart = (c: string) => /[A-Za-z_$]/.test(c);
const isIdentPart = (c: string) => /[\w$]/.test(c);
const isSpace = (c: string) => c === " " || c === "\t" || c === "\n" || c === "\r";

/** End index (exclusive) of a quoted string starting at `start`. */
function stringEnd(source: string, start: number, language: CodeLanguage): number {
  const quote = source[start];
  const triple = language === "python" && source.startsWith(quote.repeat(3), start);
  const closer = triple ? quote.repeat(3) : quote;
  // Only template literals and Python triple quotes may span lines.
  const multiline = triple || quote === "`";
  let i = start + closer.length;
  while (i < source.length) {
    if (source[i] === "\\") {
      i += 2;
    } else if (source.startsWith(closer, i)) {
      return i + closer.length;
    } else if (source[i] === "\n" && !multiline) {
      return i;
    } else {
      i += 1;
    }
  }
  return source.length;
}

function lineCommentStart(source: string, i: number, language: CodeLanguage): boolean {
  if (language === "python") return source[i] === "#";
  if (language === "aql") return source.startsWith("--", i);
  return source.startsWith("//", i);
}

/** End index (exclusive) of the run of characters from `start` that satisfy `test`. */
function runEnd(source: string, start: number, test: (c: string) => boolean): number {
  let end = start;
  while (end < source.length && test(source[end])) end += 1;
  return end;
}

function isNumberPart(c: string): boolean {
  return isDigit(c) || c === "." || c === "_";
}

function isQuote(c: string, language: CodeLanguage): boolean {
  return c === '"' || c === "'" || (language === "javascript" && c === "`");
}

function lineEnd(source: string, start: number): number {
  const end = source.indexOf("\n", start);
  return end === -1 ? source.length : end;
}

/** Reads the token that starts at `i`: its type and exclusive end index. */
function readToken(
  source: string,
  i: number,
  language: CodeLanguage,
): { type: CodeTokenType; end: number } {
  const c = source[i];
  if (isSpace(c)) return { type: "space", end: runEnd(source, i + 1, isSpace) };
  if (lineCommentStart(source, i, language)) return { type: "comment", end: lineEnd(source, i) };
  if (language === "aql" && source.startsWith("/*", i)) {
    const close = source.indexOf("*/", i + 2);
    return { type: "comment", end: close === -1 ? source.length : close + 2 };
  }
  if (isQuote(c, language)) return { type: "string", end: stringEnd(source, i, language) };
  if (isDigit(c)) return { type: "number", end: runEnd(source, i + 1, isNumberPart) };
  if (isIdentStart(c)) {
    const end = runEnd(source, i + 1, isIdentPart);
    const word = source.slice(i, end);
    const isKeyword = KEYWORDS[language].has(language === "aql" ? word.toUpperCase() : word);
    return { type: isKeyword ? "keyword" : "text", end };
  }
  return { type: "text", end: i + 1 };
}

function scan(source: string, language: CodeLanguage): CodeToken[] {
  const tokens: CodeToken[] = [];
  let i = 0;
  // AQL path predicates ([openEHR-EHR-OBSERVATION.blood_pressure.v2], [at0001])
  // hold archetype ids, not keywords, so words inside brackets stay plain text.
  let bracketDepth = 0;
  while (i < source.length) {
    const read = readToken(source, i, language);
    const { end } = read;
    let { type } = read;
    if (language === "aql") {
      if (source[i] === "[") bracketDepth += 1;
      else if (source[i] === "]") bracketDepth = Math.max(0, bracketDepth - 1);
      else if (type === "keyword" && bracketDepth > 0) type = "text";
    }
    const text = source.slice(i, end);
    const last = tokens[tokens.length - 1];
    // Merge runs of plain text (punctuation, identifiers) into one span.
    if (type === "text" && last?.type === "text") last.text += text;
    else tokens.push({ type, text });
    i = end;
  }
  return tokens;
}

/** Tokenizes a snippet into renderable, per-line typed tokens. */
export function tokenizeCode(source: string, language: CodeLanguage): CodeLine[] {
  if (!source) return [];
  const lines: CodeLine[] = [{ tokens: [] }];
  for (const token of scan(source, language)) {
    // Multi-line tokens (triple-quoted strings, whitespace) are split per line.
    const parts = token.text.split("\n");
    parts.forEach((part, index) => {
      if (index > 0) lines.push({ tokens: [] });
      if (part) lines[lines.length - 1].tokens.push({ type: token.type, text: part });
    });
  }
  return lines;
}
