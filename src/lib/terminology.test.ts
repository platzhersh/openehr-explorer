import { describe, expect, it } from "vitest";
import {
  isInternalOpenehrTerminology,
  isLookupableProperty,
  terminologySystemAnalyticsKey,
} from "./terminology";

describe("terminologySystemAnalyticsKey", () => {
  it("maps known shortcuts case-insensitively", () => {
    expect(terminologySystemAnalyticsKey("SNOMED-CT")).toBe("snomed-ct");
    expect(terminologySystemAnalyticsKey(" loinc ")).toBe("loinc");
  });

  it("maps canonical URIs of known systems to their shortcut", () => {
    expect(terminologySystemAnalyticsKey("http://snomed.info/sct")).toBe("snomed-ct");
    expect(terminologySystemAnalyticsKey("http://hl7.org/fhir/sid/icd-10")).toBe("icd-10");
  });

  it("never leaks custom system identifiers", () => {
    expect(terminologySystemAnalyticsKey("http://example.org/private-codes")).toBe("other");
    expect(terminologySystemAnalyticsKey("")).toBe("other");
  });
});

describe("isLookupableProperty", () => {
  it("follows hierarchy properties and numeric values", () => {
    expect(isLookupableProperty({ code: "parent", value: "75367002" })).toBe(true);
    expect(isLookupableProperty({ code: "child", value: "A00.1" })).toBe(true);
    expect(isLookupableProperty({ code: "363698007", value: "123456" })).toBe(true);
  });

  it("leaves booleans and free text alone", () => {
    expect(isLookupableProperty({ code: "inactive", value: "false" })).toBe(false);
    expect(isLookupableProperty({ code: "normalForm", value: "a b" })).toBe(false);
    expect(isLookupableProperty({ code: "parent", value: "" })).toBe(false);
  });
});

describe("isInternalOpenehrTerminology", () => {
  it("recognises openEHR's own terminologies", () => {
    for (const id of ["local", "openehr", " OpenEHR ", "openehr_normal_statuses", "local(1.0)"]) {
      expect(isInternalOpenehrTerminology(id)).toBe(true);
    }
  });

  it("leaves external systems alone, including ones a server may host", () => {
    for (const id of ["SNOMED-CT", "LNC205", "UCUM", "ISO_3166-1", "ISO_639-1", "", "locale"]) {
      expect(isInternalOpenehrTerminology(id)).toBe(false);
    }
  });
});
