import { describe, expect, it, vi } from "vitest";
import { cycleBoolean } from "./mbCheckbox";

function change(data: boolean | undefined) {
  const box = { tagName: "SL-CHECKBOX", checked: true, indeterminate: false };
  const field = { tagName: "MB-CHECKBOX", data, dispatchEvent: vi.fn() };
  const stopPropagation = vi.fn();
  cycleBoolean({ composedPath: () => [box, field], stopPropagation } as unknown as Event);
  return { box, field, stopPropagation };
}

describe("cycleBoolean", () => {
  it("goes back to unanswered on the click after no", () => {
    const { box, field, stopPropagation } = change(false);

    expect(field.data).toBeUndefined();
    expect(box).toMatchObject({ checked: false, indeterminate: true });
    expect(stopPropagation).toHaveBeenCalled();
    expect(field.dispatchEvent.mock.calls[0][0].type).toBe("mb-input");
  });

  it.each([undefined, true])("leaves the click to the element when it was %s", (data) => {
    const { field, stopPropagation } = change(data);

    expect(field.data).toBe(data);
    expect(stopPropagation).not.toHaveBeenCalled();
    expect(field.dispatchEvent).not.toHaveBeenCalled();
  });
});
