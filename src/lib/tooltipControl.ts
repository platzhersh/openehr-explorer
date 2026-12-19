// Lets a component show the app tooltip immediately (skipping the hover delay), e.g.
// CopyButton's "Copied!" confirmation. AppTooltip registers the implementation.
let impl: ((el: HTMLElement) => void) | null = null;

export function registerShowNow(fn: ((el: HTMLElement) => void) | null): void {
  impl = fn;
}

/** Shows the tooltip of `el` right now; no-op when no AppTooltip is mounted (stories, tests). */
export function showTooltipNow(el: HTMLElement | null | undefined): void {
  if (el) impl?.(el);
}
