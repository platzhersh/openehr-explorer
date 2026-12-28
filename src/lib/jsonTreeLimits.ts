/**
 * Child-rendering limits for JsonTreeNode (OEH-84).
 *
 * A large array (e.g. a 1,000-entry searchset Bundle) used to render every
 * element up front, costing ~175 MB of webview memory. Nodes now render a first
 * page of children and reveal the rest on demand.
 */

/** Children rendered per array/object node before "Show more" is needed. */
export const CHILD_PAGE_SIZE = 100;

/**
 * How many children to render. An active search shows everything, so a match
 * can never be hidden behind a collapsed "Show more" row.
 */
export function visibleChildCount(total: number, shown: number, searching: boolean): number {
  if (searching) return total;
  return Math.min(total, Math.max(0, shown));
}

/** The `shown` value after one "Show more" click (one more page, capped at total). */
export function nextShown(shown: number, total: number): number {
  return Math.min(total, shown + CHILD_PAGE_SIZE);
}
