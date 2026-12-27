// Flattens an openEHR ITEM_STRUCTURE (canonical JSON), e.g.
// EHR_STATUS.other_details, into labelled rows for display.

export interface ItemRow {
  depth: number;
  label: string;
  /** Null for a CLUSTER heading. */
  value: string | null;
}

type Obj = Record<string, unknown>;

function isObj(v: unknown): v is Obj {
  return v !== null && typeof v === "object" && !Array.isArray(v);
}

function list(v: unknown): Obj[] {
  return Array.isArray(v) ? v.filter(isObj) : [];
}

function text(v: unknown): string {
  return typeof v === "string" || typeof v === "number" || typeof v === "boolean" ? String(v) : "";
}

/** One-line form of a DATA_VALUE; types without one are shown as their JSON. */
export function formatDataValue(dv: unknown): string {
  if (!isObj(dv)) return text(dv);
  switch (dv._type) {
    case "DV_CODED_TEXT": {
      const code = isObj(dv.defining_code) ? dv.defining_code : {};
      const terminology = isObj(code.terminology_id) ? text(code.terminology_id.value) : "";
      return `${text(dv.value)} (${terminology}::${text(code.code_string)})`;
    }
    case "DV_QUANTITY":
      return `${text(dv.magnitude)} ${text(dv.units)}`.trim();
    case "DV_COUNT":
      return text(dv.magnitude);
    case "DV_IDENTIFIER":
      return text(dv.id);
  }
  return text(dv.value) || JSON.stringify(dv);
}

function walk(item: Obj, depth: number, rows: ItemRow[]): void {
  const label = isObj(item.name) ? text(item.name.value) : "";
  if (Array.isArray(item.items)) {
    rows.push({ depth, label, value: null });
    for (const child of list(item.items)) walk(child, depth + 1, rows);
    return;
  }
  const nullFlavour = isObj(item.null_flavour) ? text(item.null_flavour.value) : "";
  const value = item.value === undefined ? nullFlavour : formatDataValue(item.value);
  rows.push({ depth, label, value: value || "—" });
}

/** Rows for an ITEM_TREE, ITEM_LIST, ITEM_SINGLE or ITEM_TABLE; empty for anything else. */
export function itemStructureRows(structure: unknown): ItemRow[] {
  if (!isObj(structure)) return [];
  const rows: ItemRow[] = [];
  const top = isObj(structure.item) ? [structure.item] : list(structure.items ?? structure.rows);
  for (const item of top) walk(item, 0, rows);
  return rows;
}
