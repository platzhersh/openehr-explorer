import { describe, expect, it } from "vitest";
import { exportMbForm, MbFormError } from "./mbForm";

const field = (valid: boolean, label?: string, path?: string) => ({
  label,
  path,
  reportValidity: () => valid,
});

// An <mb-auto-form> whose validation failed: export() returns undefined.
const invalidForm = (mbElements: Record<string, unknown>) => ({
  export: () => undefined,
  shadowRoot: { querySelector: () => ({ mbElements }) },
});

describe("exportMbForm", () => {
  it("returns the data of a valid form", () => {
    const data = { "review/rating": 1 };
    expect(exportMbForm({ export: () => data })).toBe(data);
  });

  it("names the invalid fields instead of returning no data", () => {
    const form = invalidForm({
      a: field(false, "Satisfaction Rating"),
      b: field(true, "Customer Feedback"),
      c: field(false, "", "review/order_id/value"),
    });
    expect(() => exportMbForm(form)).toThrow(
      new MbFormError("Nothing was sent. Check these fields: Satisfaction Rating, order_id."),
    );
  });

  it("still refuses when no field can be singled out", () => {
    expect(() => exportMbForm(invalidForm({}))).toThrow("Some fields in the form are invalid");
    expect(() => exportMbForm({ export: () => undefined })).toThrow(MbFormError);
  });

  it("refuses a form that never loaded", () => {
    expect(() => exportMbForm({})).toThrow("did not load");
  });
});
