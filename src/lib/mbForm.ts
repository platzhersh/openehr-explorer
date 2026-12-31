// Reading data out of medblocks-ui's <mb-auto-form>.

/** The form has nothing to hand over, so nothing may be sent to the server. */
export class MbFormError extends Error {
  override name = "MbFormError";
}

/** Values medblocks-ui writes into the composition's context fields itself. */
export interface MbContextValues {
  time: string;
}

interface MbElement {
  autocontext?: boolean;
  label?: string;
  path?: string;
  reportValidity?: () => boolean;
}

interface MbInnerForm {
  ctx?: MbContextValues;
  mbElements?: Record<string, MbElement>;
}

interface MbAutoForm {
  ctx?: MbContextValues;
  export?: () => Record<string, unknown> | undefined;
  shadowRoot?: ParentNode | null;
}

function fieldName(element: MbElement): string {
  const segments = (element.path ?? "").split("/").filter((s) => s !== "value");
  return element.label || segments[segments.length - 1] || "unnamed field";
}

function innerForm(form: MbAutoForm): MbInnerForm | null | undefined {
  return form.shadowRoot?.querySelector("mb-form") as MbInnerForm | null | undefined;
}

/**
 * `exported` with the composition's recorded context values put back. On every
 * export medblocks-ui overwrites its hidden context fields with its own
 * defaults (event times, setting) or empties them (end time), which would
 * rewrite them on an edit. The start time is not kept: the Time field, filled
 * with the recorded one, decides it.
 */
export function keepRecordedContext(
  form: unknown,
  exported: Record<string, unknown>,
  recorded: Record<string, unknown>,
): Record<string, unknown> {
  const elements = Object.entries(innerForm(form as MbAutoForm)?.mbElements ?? {});
  const paths = new Set(
    elements
      .filter(([path, el]) => el.autocontext && !path.endsWith("context/start_time"))
      .map(([path]) => path),
  );
  const isContext = (key: string) => paths.has(key.split("|")[0]);
  const kept = Object.entries(recorded).filter(([key]) => isContext(key));
  // Drop the whole value first, so no default attribute survives beside it.
  const replaced = new Set(kept.map(([key]) => key.split("|")[0]));
  return Object.fromEntries([
    ...Object.entries(exported).filter(([key]) => !replaced.has(key.split("|")[0])),
    ...kept,
  ]);
}

// medblocks-ui doesn't say which field failed, so ask each one, the way its
// own <mb-form>.validate() does.
function invalidFields(form: MbAutoForm): string[] {
  const inner = innerForm(form);
  const invalid = Object.values(inner?.mbElements ?? {}).filter(
    (element) => element.reportValidity?.() === false,
  );
  return [...new Set(invalid.map(fieldName))];
}

/**
 * The form's data. `export()` returns `undefined`, without throwing, when any
 * field fails validation; treating that as "no data" would save an empty
 * composition (OEH-201).
 *
 * `context` is what medblocks-ui fills the composition's start and event times
 * with; without it they become the moment of the export (OEH-206).
 */
export function exportMbForm(form: unknown, context?: MbContextValues): Record<string, unknown> {
  const mbForm = form as MbAutoForm;
  if (typeof mbForm.export !== "function") {
    throw new MbFormError("The data entry form did not load, so nothing was sent.");
  }
  if (context) {
    // The inner form reads it during export(), before a re-render passes the
    // outer form's value down.
    mbForm.ctx = context;
    const inner = innerForm(mbForm);
    if (inner) inner.ctx = context;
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

/**
 * What is in the form right now, without validating it: no field is flagged and
 * nothing is refused, so it is safe to call while the user types (live preview,
 * draft). Never send the result to a server — use `exportMbForm` for that.
 * `null` when the form hasn't been built yet.
 */
export function peekMbForm(
  form: unknown,
  context: MbContextValues,
): Record<string, unknown> | null {
  if (!form) return null;
  const inner = innerForm(form as MbAutoForm) as
    | (MbInnerForm & { export?: () => Record<string, unknown> | undefined })
    | null
    | undefined;
  if (typeof inner?.export !== "function") return null;
  inner.ctx = context;
  return inner.export() ?? null;
}
