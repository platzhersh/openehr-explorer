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

// Each rule is a small sticky regex tried in order at the current position.
const RULES: [AqlTokenKind, RegExp][] = [
  ["comment", /--[^\n]*|\/\*[\s\S]*?\*\//y],
  ["string", /'(?:[^']|'')*'|"(?:[^"]|"")*"/y],
  ["param", /\$[A-Za-z_]\w*/y],
  ["number", /\d+(?:\.\d+)?/y],
  ["path", /[A-Za-z_]\w*\/[\w[\]'.,:\-=/]*/y],
  ["keyword", /[A-Za-z_]\w*/y],
];

export function tokenizeAql(text: string): AqlToken[] {
  const tokens: AqlToken[] = [];
  const push = (kind: AqlTokenKind, value: string) => {
    const last = tokens[tokens.length - 1];
    if (kind === "text" && last?.kind === "text") last.text += value;
    else tokens.push({ kind, text: value });
  };
  let pos = 0;
  while (pos < text.length) {
    let matched = false;
    for (const [kind, re] of RULES) {
      re.lastIndex = pos;
      const m = re.exec(text);
      if (!m) continue;
      const isKeyword = kind === "keyword" && KEYWORDS.has(m[0].toLowerCase());
      push(kind === "keyword" && !isKeyword ? "text" : kind, m[0]);
      pos += m[0].length;
      matched = true;
      break;
    }
    if (!matched) {
      push("text", text[pos]);
      pos++;
    }
  }
  return tokens;
}
