// Older EHRbase releases (seen on 2.7.0) return the web template unfiltered:
// HISTORY, ITEM_TREE and ELEMENT levels plus every RM attribute. Their FLAT
// format, like newer releases, uses the compact paths, so the app has to fold
// the tree the same way the openEHR SDK's web template filter does (OEH-205).

interface Node {
  id: string;
  rmType?: string;
  nodeId?: string;
  min?: number;
  max?: number;
  inputs?: unknown[];
  children?: Node[];
}

const STRUCTURES = new Set([
  "HISTORY",
  "ITEM_TREE",
  "ITEM_LIST",
  "ITEM_SINGLE",
  "ITEM_TABLE",
  "ITEM_STRUCTURE",
]);
const EVENTS = new Set(["EVENT", "POINT_EVENT", "INTERVAL_EVENT"]);
// Never shown, even where the RM requires them.
const HIDDEN = new Set([
  "name",
  "archetype_node_id",
  "origin",
  "media_type",
  "upper_included",
  "lower_included",
  "upper_unbounded",
  "lower_unbounded",
]);
// Optional RM attributes that stay, by the type of their parent.
const KEPT: Record<string, string> = {
  ACTIVITY: "timing",
  INSTRUCTION: "expiry_time",
  ISM_TRANSITION: "transition",
  COMPOSITION: "context",
};

function isUnfiltered(node: Node): boolean {
  return STRUCTURES.has(node.rmType ?? "") || (node.children ?? []).some(isUnfiltered);
}

// RM attributes come without the archetype's node id.
function isHiddenAttribute(node: Node, parent: Node): boolean {
  if (node.nodeId) return false;
  if (KEPT[parent.rmType ?? ""] === node.id) return false;
  return HIDDEN.has(node.id) || node.min === 0;
}

// Siblings that end up with the same id are numbered: comment, comment2, …
function uniqueIds(children: Node[]): Node[] {
  const seen = new Map<string, number>();
  return children.map((child) => {
    const count = (seen.get(child.id) ?? 0) + 1;
    seen.set(child.id, count);
    return count === 1 ? child : { ...child, id: `${child.id}${count}` };
  });
}

// An ACTION lists one ISM transition per careflow step; the compact form has one.
function withOneTransition(children: Node[]): Node[] {
  const first = children.find((child) => child.rmType === "ISM_TRANSITION");
  return children.filter((child) => child.rmType !== "ISM_TRANSITION" || child === first);
}

// The node, or the nodes that take its place.
function fold(node: Node, parent: Node | undefined): Node[] {
  if (parent && isHiddenAttribute(node, parent)) return [];
  if (node.rmType === "CODE_PHRASE" && parent?.rmType === "DV_CODED_TEXT") return [];

  const children = uniqueIds(
    withOneTransition(node.children ?? []).flatMap((child) => fold(child, node)),
  );

  if (STRUCTURES.has(node.rmType ?? "")) return children;

  // A single value takes the element's place, under the element's id.
  if (node.rmType === "ELEMENT" && children.length === 1) {
    return [{ ...children[0], id: node.id, min: node.min, max: node.max }];
  }

  const events = (parent?.children ?? []).filter((sibling) => EVENTS.has(sibling.rmType ?? ""));
  if (EVENTS.has(node.rmType ?? "") && node.max === 1 && events.length === 1) return children;

  const folded: Node = { ...node, children };
  if (node.rmType === "DV_CODED_TEXT" && !node.inputs?.length) {
    const code = node.children?.find((child) => child.rmType === "CODE_PHRASE");
    if (code?.inputs) folded.inputs = code.inputs;
  }
  if (!children.length) delete folded.children;
  return [folded];
}

/** `tree` in the compact form; one that is already compact is returned as is. */
export function compactWebTemplateTree<T extends object>(tree: T): T {
  const root = tree as unknown as Node;
  return isUnfiltered(root) ? (fold(root, undefined)[0] as unknown as T) : tree;
}
