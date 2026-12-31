import type { Directive } from "vue";

/**
 * `v-list-keyboard` — ↑/↓/Home/End move focus between the rows of a list.
 * Rows are the elements marked `data-list-item` (the primary button of each
 * row). Tab still visits every control as before; this only adds the shortcut,
 * so a long list can be crossed without a Tab per row and its extra buttons.
 */

/** Index to focus for a key press, or null when the key isn't a list key. */
export function nextListIndex(key: string, index: number, count: number): number | null {
  if (count === 0 || index < 0) return null;
  switch (key) {
    case "ArrowDown":
      return Math.min(index + 1, count - 1);
    case "ArrowUp":
      return Math.max(index - 1, 0);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}

const handlers = new WeakMap<HTMLElement, (event: KeyboardEvent) => void>();

export const vListKeyboard: Directive<HTMLElement> = {
  mounted(el) {
    const onKeydown = (event: KeyboardEvent) => {
      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
      const current = event.target as HTMLElement | null;
      if (!current?.matches("[data-list-item]")) return;
      const items = Array.from(el.querySelectorAll<HTMLElement>("[data-list-item]"));
      const next = nextListIndex(event.key, items.indexOf(current), items.length);
      if (next === null) return;
      event.preventDefault();
      items[next]?.focus();
    };
    handlers.set(el, onKeydown);
    el.addEventListener("keydown", onKeydown);
  },
  unmounted(el) {
    const onKeydown = handlers.get(el);
    if (onKeydown) el.removeEventListener("keydown", onKeydown);
    handlers.delete(el);
  },
};
