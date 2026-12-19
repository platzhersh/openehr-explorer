import { onBeforeUnmount, watch, type Ref } from "vue";

/**
 * Keyboard model for the app's expand/collapse trees (composition tree, JSON
 * tree, directory tree). Each tree row is a real `<button>` that carries
 * `aria-expanded`; this adds the arrow-key behaviour people expect from a tree
 * on top of that, and turns the rows into a single Tab stop (roving tabindex)
 * so a large tree no longer costs one Tab press per row.
 *
 * Markup contract (inside the tree root):
 *   - `data-tree-node` on the element wrapping a node and its children
 *   - `data-tree-row` on the focusable button of that node (first one in the
 *     node, so the node's own row precedes its children in document order)
 *   - `aria-expanded` on rows that can expand
 *   - `data-tree-locked` on an open row that cannot collapse right now (← then goes to the parent)
 *
 * Keys: ↓/↑ next/previous visible row · Home/End first/last · → expand, or
 * move to the first child when already open · ← collapse, or move to the parent.
 * Enter/Space keep their native button behaviour.
 */

export type TreeAction = { type: "focus"; index: number } | { type: "toggle" } | null;

export interface TreeKeyState {
  /** Index of the focused row among all visible rows. */
  index: number;
  count: number;
  /** `aria-expanded` of the focused row; `null` when the row cannot expand. */
  expanded: boolean | null;
  parentIndex: number | null;
  firstChildIndex: number | null;
  /** The row is open but cannot be collapsed right now (e.g. a search forces it open). */
  locked?: boolean;
}

export const TREE_KEYS = ["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight", "Home", "End"];

function focusAction(index: number): TreeAction {
  return { type: "focus", index };
}

function verticalAction(key: string, s: TreeKeyState): TreeAction {
  const last = s.count - 1;
  const target =
    {
      ArrowDown: s.index + 1,
      ArrowUp: s.index - 1,
      Home: 0,
      End: last,
    }[key] ?? s.index;
  const clamped = Math.min(Math.max(target, 0), last);
  return clamped === s.index ? null : focusAction(clamped);
}

function arrowRightAction(s: TreeKeyState): TreeAction {
  if (s.expanded === false) return { type: "toggle" };
  if (s.expanded === true && s.firstChildIndex !== null) return focusAction(s.firstChildIndex);
  return null;
}

function arrowLeftAction(s: TreeKeyState): TreeAction {
  if (s.expanded === true && !s.locked) return { type: "toggle" };
  return s.parentIndex === null ? null : focusAction(s.parentIndex);
}

/** What a key press does, given where focus is. Pure so it is unit-testable. */
export function treeKeyAction(key: string, s: TreeKeyState): TreeAction {
  if (key === "ArrowRight") return arrowRightAction(s);
  if (key === "ArrowLeft") return arrowLeftAction(s);
  if (["ArrowDown", "ArrowUp", "Home", "End"].includes(key)) return verticalAction(key, s);
  return null;
}

const ROW = "[data-tree-row]";
const NODE = "[data-tree-node]";

function readExpanded(row: HTMLElement): boolean | null {
  const value = row.getAttribute("aria-expanded");
  if (value === null) return null;
  return value === "true";
}

/**
 * Attach the tree keyboard model to `rootRef` (the outermost element of the
 * tree). Pass a falsy `enabled` for the inner levels of a recursive tree
 * component so only the root listens.
 */
export function useTreeKeyboard(
  rootRef: Ref<HTMLElement | null>,
  enabled: () => boolean = () => true,
) {
  let root: HTMLElement | null = null;
  let observer: MutationObserver | null = null;
  let active: HTMLElement | null = null;

  const rows = () => (root ? Array.from(root.querySelectorAll<HTMLElement>(ROW)) : []);

  /** Exactly one row is tabbable: the last focused one, else the first. */
  function syncTabStops() {
    const all = rows();
    if (all.length === 0) return;
    const current = active && all.includes(active) ? active : all[0]!;
    for (const row of all) row.tabIndex = row === current ? 0 : -1;
  }

  function onFocusIn(event: FocusEvent) {
    const row = (event.target as HTMLElement | null)?.closest<HTMLElement>(ROW);
    if (!row || row !== event.target) return;
    active = row;
    syncTabStops();
  }

  function onKeydown(event: KeyboardEvent) {
    if (!TREE_KEYS.includes(event.key) || event.altKey || event.ctrlKey || event.metaKey) return;
    const row = event.target as HTMLElement | null;
    // Only the row button itself: arrow keys keep working inside nested controls.
    if (!row?.matches(ROW)) return;
    const all = rows();
    const index = all.indexOf(row);
    if (index === -1) return;

    const node = row.closest<HTMLElement>(NODE);
    const parentNode = node?.parentElement?.closest<HTMLElement>(NODE) ?? null;
    const parentRow = parentNode?.querySelector<HTMLElement>(ROW) ?? null;
    const next = all[index + 1];
    const action = treeKeyAction(event.key, {
      index,
      count: all.length,
      expanded: readExpanded(row),
      parentIndex: parentRow ? all.indexOf(parentRow) : null,
      firstChildIndex: next && node?.contains(next) ? index + 1 : null,
      locked: row.dataset.treeLocked !== undefined,
    });

    // Handled keys never scroll the pane, even when they are a no-op at an edge.
    event.preventDefault();
    if (action?.type === "toggle") row.click();
    else if (action?.type === "focus") all[action.index]?.focus();
  }

  function detach() {
    root?.removeEventListener("keydown", onKeydown);
    root?.removeEventListener("focusin", onFocusIn);
    observer?.disconnect();
    observer = null;
    root = null;
  }

  watch(
    rootRef,
    (el) => {
      detach();
      if (!el || !enabled()) return;
      root = el;
      root.addEventListener("keydown", onKeydown);
      root.addEventListener("focusin", onFocusIn);
      // Rows come and go as nodes expand and collapse; keep one tab stop.
      observer = new MutationObserver(syncTabStops);
      observer.observe(root, { childList: true, subtree: true });
      syncTabStops();
    },
    { flush: "post", immediate: true },
  );

  onBeforeUnmount(detach);
}
