import { describe, expect, it } from "vitest";
import { columnHeaders } from "./columns";

describe("columnHeaders", () => {
  it("prefers the alias over the path", () => {
    expect(columnHeaders([{ name: "order_id", path: "c/uid/value" }])).toEqual(["order_id"]);
  });

  it("shows the path of a column without an alias", () => {
    expect(columnHeaders([{ name: "#0", path: "e/ehr_id/value" }])).toEqual(["e/ehr_id/value"]);
  });

  it("keeps the placeholder when there is no path either, as for COUNT(*)", () => {
    expect(columnHeaders([{ name: "#0", path: null }])).toEqual(["#0"]);
  });

  it("keeps headers unique so a JSON export drops no column", () => {
    expect(
      columnHeaders([
        { name: "value", path: "c/a" },
        { name: "value", path: "c/b" },
        { name: "n", path: null },
        { name: "n", path: null },
      ]),
    ).toEqual(["c/a", "c/b", "n", "n (2)"]);
  });
});
