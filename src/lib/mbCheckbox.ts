/**
 * medblocks-ui draws an unanswered DV_BOOLEAN as a dash, but a click only ever
 * toggles between yes and no (OEH-210). This makes the third click go back to
 * unanswered: dash → yes → no → dash.
 *
 * Attach in the capture phase, so it runs before the element stores the click.
 */
export function cycleBoolean(event: Event): void {
  const path = event.composedPath() as unknown as Array<{ tagName?: string }>;
  const field = path.find((node) => node.tagName === "MB-CHECKBOX") as
    | (EventTarget & { data?: boolean | null })
    | undefined;
  if (!field || field.data !== false) return;

  event.stopPropagation();
  field.data = undefined;
  const box = path[0] as { checked?: boolean; indeterminate?: boolean };
  box.checked = false;
  box.indeterminate = true;
  // What the element itself emits after a change.
  field.dispatchEvent(new CustomEvent("mb-input", { bubbles: true, composed: true }));
}
