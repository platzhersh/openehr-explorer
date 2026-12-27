// Adapts a web template to what medblocks-ui's <mb-auto-form> can render, and
// converts FLAT keys between the server's spelling and the adapted form's.

interface Node {
  id?: string;
  rmType?: string;
  min?: number | string;
  max?: number | string;
  inContext?: boolean | null;
  inputs?: { validation?: { range?: Range } }[];
  children?: Node[];
  [key: string]: unknown;
}

interface Range {
  min?: number;
  minOp?: string;
  max?: number;
  maxOp?: string;
}

const IDENTIFIER_PARTS = {
  id: "ID",
  type: "Type",
  issuer: "Issuer",
  assigner: "Assigner",
} as const;

// Marks an identifier input in the form's paths: `…/~id` stands for `…|id`.
const MARK = "~";

/**
 * medblocks-ui takes a count's input limits from the node's occurrences instead
 * of its value range (OEH-203), so the range is written where it looks.
 */
function adaptCount(node: Node): Node {
  const range = node.inputs?.[0]?.validation?.range ?? {};
  // Counts are whole numbers, so an exclusive bound is the next one inwards.
  const min = range.min === undefined ? -Infinity : range.min + (range.minOp === ">" ? 1 : 0);
  const max = range.max === undefined ? Infinity : range.max - (range.maxOp === "<" ? 1 : 0);
  return {
    ...node,
    // medblocks reads `max === -1` as "repeatable" and indexes the path. Keep
    // the index, since `max` is about to hold the value limit.
    id: node.max === -1 ? `${node.id}:0` : node.id,
    // Strings, so a value limit of -1 isn't taken for "repeatable".
    min: String(min),
    max: String(max),
  };
}

/**
 * medblocks-ui has no input for DV_IDENTIFIER and leaves it out (OEH-204), so
 * it is shown as a group with one text input per attribute.
 */
function adaptIdentifier(node: Node): Node {
  return {
    ...node,
    children: Object.entries(IDENTIFIER_PARTS).map(([attribute, label]) => ({
      id: `${MARK}${attribute}`,
      name: label,
      rmType: "DV_TEXT",
      min: 0,
      max: 1,
      inputs: [{}],
    })),
  };
}

function adaptNode(node: Node): Node {
  if (node.inContext) return node;
  if (node.children?.length) return { ...node, children: node.children.map(adaptNode) };
  if (node.rmType === "DV_COUNT") return adaptCount(node);
  if (node.rmType === "DV_IDENTIFIER") return adaptIdentifier(node);
  return node;
}

/** The template to hand to <mb-auto-form>; takes a normalized web template. */
export function adaptForMedblocks(webTemplate: Record<string, unknown>): Record<string, unknown> {
  const tree = webTemplate?.tree as Node | undefined;
  return tree ? { ...webTemplate, tree: adaptNode(tree) } : webTemplate;
}

const withoutIndices = (path: string) => path.replace(/:\d+/g, "");

function identifierPaths(node: Node, parent: string, found: Set<string>): Set<string> {
  const path = parent ? `${parent}/${node.id}` : String(node.id);
  if (node.rmType === "DV_IDENTIFIER") found.add(withoutIndices(path));
  else for (const child of node.children ?? []) identifierPaths(child, path, found);
  return found;
}

/**
 * Server FLAT data in the form's spelling, for `import()`: without this an
 * identifier's `…|id` doesn't reach its input.
 */
export function toFormData(
  flat: Record<string, unknown>,
  webTemplate: Record<string, unknown>,
): Record<string, unknown> {
  const tree = webTemplate?.tree as Node | undefined;
  if (!tree) return flat;
  const identifiers = identifierPaths(tree, "", new Set());
  return Object.fromEntries(
    Object.entries(flat).map(([key, value]) => {
      const [path, attribute] = key.split("|");
      const isIdentifier = attribute in IDENTIFIER_PARTS && identifiers.has(withoutIndices(path));
      return [isIdentifier ? `${path}/${MARK}${attribute}` : key, value];
    }),
  );
}

/** A key from the form's `export()` in FLAT spelling. */
export function fromFormKey(key: string): string {
  return key.replace(new RegExp(`/${MARK}(?=[a-z]+$)`), "|");
}
