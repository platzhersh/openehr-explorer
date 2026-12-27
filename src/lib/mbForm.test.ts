import { describe, expect, it } from "vitest";
import { exportMbForm, peekMbForm, keepRecordedContext, MbFormError } from "./mbForm";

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

describe("context values (OEH-206)", () => {
  const formWith = (elements: Record<string, { autocontext?: boolean }>) => {
    const inner: { ctx?: unknown; mbElements: typeof elements } = { mbElements: elements };
    return { shadowRoot: { querySelector: () => inner }, inner };
  };

  it("gives the time to the form before exporting", () => {
    const { shadowRoot, inner } = formWith({});
    let seen: unknown;
    const form = {
      shadowRoot,
      export: () => {
        seen = inner.ctx;
        return {};
      },
    };
    exportMbForm(form, { time: "2020-03-04T05:06:07.000Z" });
    expect(seen).toEqual({ time: "2020-03-04T05:06:07.000Z" });
  });

  it("keeps recorded context values, but not the start time", () => {
    const form = formWith({
      "t/context/start_time": { autocontext: true },
      "t/context/end_time": { autocontext: true },
      "t/context/setting": { autocontext: true },
      "t/obs/event:0/time": { autocontext: true },
      "t/obs/event:0/date": {},
    });
    const exported = {
      "t/context/start_time": "new",
      "t/context/setting|code": "238",
      "t/context/setting|value": "other care",
      "t/obs/event:0/time": "new",
      "t/obs/event:0/date": "edited",
    };
    const recorded = {
      "t/context/start_time": "old",
      "t/context/end_time": "old-end",
      "t/context/setting|code": "225",
      "t/obs/event:0/time": "old-event",
      "t/obs/event:0/date": "recorded",
      "t/obs/event:1/time": "deleted event",
    };
    expect(keepRecordedContext(form, exported, recorded)).toEqual({
      "t/context/start_time": "new",
      "t/context/end_time": "old-end",
      "t/context/setting|code": "225",
      "t/obs/event:0/time": "old-event",
      "t/obs/event:0/date": "edited",
    });
  });
});

describe("peekMbForm", () => {
  it("is null while there is no form to read", () => {
    expect(peekMbForm(null, { time: "t" })).toBeNull();
    expect(peekMbForm({ shadowRoot: null }, { time: "t" })).toBeNull();
  });

  it("reads the inner form without going through the validating export", () => {
    const inner = { export: () => ({ "a/b": 1 }) };
    const form = {
      shadowRoot: { querySelector: () => inner },
      export: () => {
        throw new Error("validates");
      },
    };
    expect(peekMbForm(form, { time: "t" })).toEqual({ "a/b": 1 });
  });
});
