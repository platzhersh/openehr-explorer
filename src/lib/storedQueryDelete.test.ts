import { describe, expect, it } from "vitest";
import { supportsStoredQueryDelete } from "./storedQueryDelete";

describe("supportsStoredQueryDelete", () => {
  it("is offered for EHRbase and FerroEHR when the query has a version", () => {
    expect(supportsStoredQueryDelete("ehrbase", "1.0.0")).toBe(true);
    expect(supportsStoredQueryDelete("ferro_ehr", "1.0.0")).toBe(true);
  });

  it("is not offered without a version", () => {
    expect(supportsStoredQueryDelete("ehrbase", null)).toBe(false);
    expect(supportsStoredQueryDelete("ferro_ehr", "")).toBe(false);
  });

  it("is not offered where no admin route is known", () => {
    expect(supportsStoredQueryDelete("better_platform", "1.0.0")).toBe(false);
    expect(supportsStoredQueryDelete("generic", "1.0.0")).toBe(false);
    expect(supportsStoredQueryDelete(undefined, "1.0.0")).toBe(false);
  });
});
