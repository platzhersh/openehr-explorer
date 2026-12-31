import { describe, expect, it } from "vitest";
import { languageOptions } from "./languageOptions";

describe("languageOptions", () => {
  it("offers a composition language outside the common ones", () => {
    expect(languageOptions([], "fi")).toContainEqual({ code: "fi", label: "Finnish" });
  });

  it("adds the template's languages once each", () => {
    const codes = languageOptions(["en", "sv"], "sv").map((o) => o.code);
    expect(codes).toEqual(["en", "de", "fr", "es", "sv"]);
  });

  it("keeps the saved language after another one is selected", () => {
    expect(languageOptions([], "de", "fi").map((o) => o.code)).toContain("fi");
  });

  it("keeps a malformed code as it is", () => {
    expect(languageOptions([], "not a code")).toContainEqual({
      code: "not a code",
      label: "not a code",
    });
  });
});
