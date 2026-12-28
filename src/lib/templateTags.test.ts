import { describe, expect, it } from "vitest";
import { parseTagFilter } from "./templateTags";

describe("parseTagFilter", () => {
  it("splits on & and keeps alternatives together", () => {
    expect(parseTagFilter(" ward:icu | ward:er & wound ")).toEqual(["ward:icu|ward:er", "wound"]);
  });

  it("keeps spaces inside values", () => {
    expect(parseTagFilter("custodian:openEHR Foundation")).toEqual([
      "custodian:openEHR Foundation",
    ]);
  });

  it("drops empty criteria", () => {
    expect(parseTagFilter(" & | ")).toEqual([]);
  });
});
