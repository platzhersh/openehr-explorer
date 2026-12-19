import { nextTick, onBeforeUnmount, watch, type Ref } from "vue";

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * Index to focus when Tab / Shift+Tab is pressed inside a trap of `count`
 * focusable elements, or `null` when the browser's default movement is fine.
 * `current` is the index of the focused element, or -1 when focus is outside
 * the trap. Returns -1 when the trap has nothing focusable (Tab must then be
 * swallowed rather than escape). Pure so it can be unit-tested without a DOM.
 */
export function nextTrapIndex(count: number, current: number, shift: boolean): number | null {
  if (count === 0) return -1;
  if (current === -1) return shift ? count - 1 : 0;
  if (!shift && current === count - 1) return 0;
  if (shift && current === 0) return count - 1;
  return null;
}

function visibleFocusable(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
    (el) => !el.closest("[inert]") && el.getClientRects().length > 0,
  );
}

/** First element to focus when a dialog opens (see `useFocusTrap`). */
function initialFocusTarget(root: HTMLElement): HTMLElement | null {
  return (
    root.querySelector<HTMLElement>("[data-autofocus]") ??
    root.querySelector<HTMLElement>(
      ".dialog-body input:not([disabled]):not([type='hidden']), .dialog-body select:not([disabled]), .dialog-body textarea:not([disabled])",
    ) ??
    visibleFocusable(root)[0] ??
    null
  );
}

/**
 * Keyboard behaviour for a modal that is a plain `div` overlay (as opposed to
 * a native `<dialog>`, which `useModalDialog` handles): moves focus into the
 * dialog when it appears, keeps Tab / Shift+Tab inside it, and puts focus back
 * on the element that opened it once it goes away.
 *
 * Initial focus goes to `[data-autofocus]` if present (use it on the safe
 * button of a destructive dialog), else the first field in `.dialog-body`,
 * else the first focusable element.
 *
 * Pass the element that wraps the dialog (the overlay). It may be behind a
 * `v-if`; the trap is active only while the ref holds an element. Give the
 * dialog `role="dialog"`, `aria-modal="true"` and an accessible name yourself.
 */
export function useFocusTrap(containerRef: Ref<HTMLElement | null>) {
  let opener: HTMLElement | null = null;

  function onKeydown(event: KeyboardEvent) {
    const root = containerRef.value;
    if (event.key !== "Tab" || event.defaultPrevented || !root) return;
    const active = document.activeElement;
    // Focus is in another dialog stacked on top (e.g. a ConfirmDialog): not ours to manage.
    if (!root.contains(active) && active && active !== document.body) return;
    const items = visibleFocusable(root);
    const next = nextTrapIndex(
      items.length,
      active ? items.indexOf(active as HTMLElement) : -1,
      event.shiftKey,
    );
    if (next === null) return;
    event.preventDefault();
    (next === -1 ? root : items[next]).focus();
  }

  function restoreFocus() {
    const target = opener;
    opener = null;
    if (target?.isConnected) void nextTick(() => target.focus());
  }

  watch(
    containerRef,
    (el, previous) => {
      if (el) {
        opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        window.addEventListener("keydown", onKeydown, true);
        initialFocusTarget(el)?.focus();
      } else if (previous) {
        window.removeEventListener("keydown", onKeydown, true);
        restoreFocus();
      }
    },
    // "post": the element must be rendered (and visible) before it can take focus.
    { flush: "post" },
  );

  // A component that owns the overlay directly is torn down with its template
  // refs, so the watcher never sees the `null`; clean up here for that case.
  onBeforeUnmount(() => {
    window.removeEventListener("keydown", onKeydown, true);
    restoreFocus();
  });
}
