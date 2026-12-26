// Reading data out of medblocks-ui's <mb-auto-form>.

/** The form has nothing to hand over, so nothing may be sent to the server. */
export class MbFormError extends Error {
  override name = "MbFormError";
}

interface MbElement {
  label?: string;
  path?: string;
  reportValidity?: () => boolean;
}

interface MbAutoForm {
  export?: () => Record<string, unknown> | undefined;
  shadowRoot?: ParentNode | null;
}

function fieldName(element: MbElement): string {
  const segments = (element.path ?? "").split("/").filter((s) => s !== "value");
  return element.label || segments[segments.length - 1] || "unnamed field";
}

// medblocks-ui doesn't say which field failed, so ask each one, the way its
// own <mb-form>.validate() does.
function invalidFields(form: MbAutoForm): string[] {
  const inner = form.shadowRoot?.querySelector("mb-form") as
    | { mbElements?: Record<string, MbElement> }
    | null
    | undefined;
  const invalid = Object.values(inner?.mbElements ?? {}).filter(
    (element) => element.reportValidity?.() === false,
  );
  return [...new Set(invalid.map(fieldName))];
}

/**
 * The form's data. `export()` returns `undefined`, without throwing, when any
 * field fails validation; treating that as "no data" would save an empty
 * composition (OEH-201).
 */
export function exportMbForm(form: unknown): Record<string, unknown> {
  const mbForm = form as MbAutoForm;
  if (typeof mbForm.export !== "function") {
    throw new MbFormError("The data entry form did not load, so nothing was sent.");
  }
  const data = mbForm.export();
  if (data) return data;
  const fields = invalidFields(mbForm);
  throw new MbFormError(
    fields.length
      ? `Nothing was sent. Check these fields: ${fields.join(", ")}.`
      : "Nothing was sent. Some fields in the form are invalid.",
  );
}
