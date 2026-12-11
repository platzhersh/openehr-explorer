// Minimal Python / JavaScript tokenizer used by CodeViewer.vue for the
// "Copy as code" snippets in the Request Inspector (OEH-177). Same approach as
// lib/bash.ts: walk the text once into typed tokens, then render them as plain
// Vue interpolation (no `v-html`). It is a scanner, not a regex pile, and not a
// full grammar: it only has to colour what src/lib/snippets.ts generates.

export type CodeLanguage = "python" | "javascript";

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

const KEYWORDS: Record<CodeLanguage, Set<string>> = {
  python: PYTHON_KEYWORDS,
  javascript: JAVASCRIPT_KEYWORDS,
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
  return language === "python" ? source[i] === "#" : source.startsWith("//", i);
}

function scan(source: string, language: CodeLanguage): CodeToken[] {
  const keywords = KEYWORDS[language];
  const tokens: CodeToken[] = [];
  const push = (type: CodeTokenType, text: string) => {
    const last = tokens[tokens.length - 1];
    // Merge runs of plain text (punctuation, identifiers) into one span.
    if (type === "text" && last?.type === "text") last.text += text;
    else tokens.push({ type, text });
  };

  let i = 0;
  while (i < source.length) {
    const c = source[i];
    let end = i + 1;
    let type: CodeTokenType = "text";
    if (isSpace(c)) {
      while (end < source.length && isSpace(source[end])) end += 1;
      type = "space";
    } else if (lineCommentStart(source, i, language)) {
      end = source.indexOf("\n", i);
      if (end === -1) end = source.length;
      type = "comment";
    } else if (c === '"' || c === "'" || (language === "javascript" && c === "`")) {
      end = stringEnd(source, i, language);
      type = "string";
    } else if (isDigit(c)) {
      while (end < source.length && /[\d._]/.test(source[end])) end += 1;
      type = "number";
    } else if (isIdentStart(c)) {
      while (end < source.length && isIdentPart(source[end])) end += 1;
      type = keywords.has(source.slice(i, end)) ? "keyword" : "text";
    }
    push(type, source.slice(i, end));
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
