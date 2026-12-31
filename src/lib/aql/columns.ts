import type { AqlColumn } from "../../stores/query";

/** The name a server gives a column that has no `AS` alias (EHRbase: `#0`). */
const PLACEHOLDER_NAME = /^#\d+$/;

/**
 * One header per result column: the alias where the query gave one, else the path.
 * Headers are unique, because the JSON export uses them as object keys.
 */
export function columnHeaders(columns: AqlColumn[]): string[] {
  const names = columns.map((c) =>
    c.name && !PLACEHOLDER_NAME.test(c.name) ? c.name : c.path || c.name,
  );
  const used = new Set<string>();
  return names.map((name, i) => {
    const base = names.indexOf(name) === names.lastIndexOf(name) ? name : columns[i].path || name;
    let header = base;
    let n = 1;
    while (used.has(header)) header = `${base} (${++n})`;
    used.add(header);
    return header;
  });
}
