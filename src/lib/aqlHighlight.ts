// Dependency-free AQL tokenizer for the read-only web viewer (OEH-176). The
// app's editor highlights with CodeMirror; the static site cannot bundle that
// cheaply, so it uses this instead. Token kinds map to CSS classes.

export type AqlTokenKind = "keyword" | "string" | "number" | "path" | "param" | "comment" | "text";
export interface AqlToken {
  kind: AqlTokenKind;
  text: string;
}

const KEYWORDS = new Set(
  (
    "select from where order by limit offset distinct top contains and or not matches exists " +
    "like in between is null as asc desc ascending descending forward backward " +
    "count min max sum avg ehr composition observation evaluation instruction action admin_entry " +
    "cluster element section version version_container ehr_status event_context"
  ).split(" "),
);

// Alternation order matters: comments and strings first, then paths, then words.
const TOKEN =
  /(--[^\n]*|\/\*[\s\S]*?\*\/)|('(?:[^']|'')*'|"(?:[^"]|"")*")|(\$[A-Za-z_]\w*)|(\d+(?:\.\d+)?)|([A-Za-z_]\w*(?:\/[\w\[\]'.,:\-=]+)+|[A-Za-z_]\w*\/)|([A-Za-z_]\w*)|([\s\S])/g;

export function tokenizeAql(text: string): AqlToken[] {
  const tokens: AqlToken[] = [];
  const push = (kind: AqlTokenKind, value: string) => {
    const last = tokens[tokens.length - 1];
    if (last && last.kind === kind && kind === "text") last.text += value;
    else tokens.push({ kind, text: value });
  };
  for (const m of text.matchAll(TOKEN)) {
    if (m[1] !== undefined) push("comment", m[1]);
    else if (m[2] !== undefined) push("string", m[2]);
    else if (m[3] !== undefined) push("param", m[3]);
    else if (m[4] !== undefined) push("number", m[4]);
    else if (m[5] !== undefined) push("path", m[5]);
    else if (m[6] !== undefined) push(KEYWORDS.has(m[6].toLowerCase()) ? "keyword" : "text", m[6]);
    else push("text", m[7]);
  }
  return tokens;
}
