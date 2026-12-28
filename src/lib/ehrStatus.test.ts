import { describe, expect, it } from "vitest";
import { validateSubject } from "./ehrStatus";

describe("validateSubject", () => {
  it("keeps the current subject when both fields are empty", () => {
    expect(validateSubject("", "  ")).toEqual({ ok: true });
  });

  it("returns trimmed values when both are filled", () => {
    expect(validateSubject(" ch.ahv ", " 756.1 ")).toEqual({
      ok: true,
      namespace: "ch.ahv",
      id: "756.1",
    });
  });

  it("rejects a half-filled pair", () => {
    expect(validateSubject("ch.ahv", "").ok).toBe(false);
    expect(validateSubject("", "756.1").ok).toBe(false);
  });
});
