import { describe, expect, it } from "vitest";
import { formatDataValue, itemStructureRows } from "./item-structure";

const name = (value: string) => ({ _type: "DV_TEXT", value });

describe("itemStructureRows", () => {
  it("flattens a tree with a nested cluster", () => {
    const rows = itemStructureRows({
      _type: "ITEM_TREE",
      items: [
        { _type: "ELEMENT", name: name("Ward"), value: name("A1") },
        {
          _type: "CLUSTER",
          name: name("Consent"),
          items: [{ _type: "ELEMENT", name: name("Signed"), null_flavour: { value: "unknown" } }],
        },
      ],
    });
    expect(rows).toEqual([
      { depth: 0, label: "Ward", value: "A1" },
      { depth: 0, label: "Consent", value: null },
      { depth: 1, label: "Signed", value: "unknown" },
    ]);
  });

  it("reads ITEM_SINGLE", () => {
    const item = { name: name("Flag"), value: { _type: "DV_BOOLEAN", value: false } };
    expect(itemStructureRows({ _type: "ITEM_SINGLE", item })).toEqual([
      { depth: 0, label: "Flag", value: "false" },
    ]);
  });

  it("returns nothing for a missing structure", () => {
    expect(itemStructureRows(undefined)).toEqual([]);
  });
});

describe("formatDataValue", () => {
  it("formats coded text, quantities and identifiers", () => {
    expect(
      formatDataValue({
        _type: "DV_CODED_TEXT",
        value: "Granted",
        defining_code: { terminology_id: { value: "local" }, code_string: "at0005" },
      }),
    ).toBe("Granted (local::at0005)");
    expect(formatDataValue({ _type: "DV_QUANTITY", magnitude: 0, units: "kg" })).toBe("0 kg");
    expect(formatDataValue({ _type: "DV_IDENTIFIER", id: "123" })).toBe("123");
  });

  it("falls back to JSON for other types", () => {
    const dv = { _type: "DV_PROPORTION", numerator: 1, denominator: 2 };
    expect(formatDataValue(dv)).toBe(JSON.stringify(dv));
  });
});
