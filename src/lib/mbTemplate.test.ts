import { describe, expect, it } from "vitest";
import { adaptForMedblocks, fromFormKey, toFormData } from "./mbTemplate";

type Node = { id: string; children?: Node[]; [key: string]: unknown };

const template = (...children: Node[]) => ({ tree: { id: "tpl", max: 1, children } });
const count = (range: object | undefined, max = 1): Node => ({
  id: "rating",
  rmType: "DV_COUNT",
  min: 1,
  max,
  inputs: [{ validation: range ? { range } : undefined }],
});
const identifier = (max = 1): Node => ({ id: "order_id", rmType: "DV_IDENTIFIER", min: 1, max });
const adapted = (node: Node) => (adaptForMedblocks(template(node)).tree as Node).children![0];

describe("adaptForMedblocks", () => {
  it("limits a count by its value range, not its occurrences (OEH-203)", () => {
    const node = adapted(count({ min: 0, minOp: ">=", max: 5, maxOp: "<=" }));
    expect(node).toMatchObject({ id: "rating", min: "0", max: "5" });
  });

  it("moves exclusive bounds inwards", () => {
    const node = adapted(count({ min: 0, minOp: ">", max: 5, maxOp: "<" }));
    expect(node).toMatchObject({ min: "1", max: "4" });
  });

  it("leaves a count without a range unlimited", () => {
    expect(adapted(count(undefined))).toMatchObject({ min: "-Infinity", max: "Infinity" });
  });

  it("keeps a repeatable count indexed", () => {
    expect(adapted(count({ max: 5 }, -1))).toMatchObject({ id: "rating:0", max: "5" });
  });

  it("shows an identifier as one input per attribute (OEH-204)", () => {
    const node = adapted(identifier(-1));
    expect(node.max).toBe(-1);
    expect(node.children!.map((c) => [c.id, c.name])).toEqual([
      ["~id", "ID"],
      ["~type", "Type"],
      ["~issuer", "Issuer"],
      ["~assigner", "Assigner"],
    ]);
  });

  it("does not change the template it was given", () => {
    const original = template(identifier(), count({ max: 5 }));
    const copy = structuredClone(original);
    adaptForMedblocks(original);
    expect(original).toEqual(copy);
  });
});

describe("identifier FLAT keys", () => {
  const wt = template({ id: "group", max: -1, children: [identifier(-1)] });

  it("converts server keys for import and back for export", () => {
    const flat = { "tpl/group:1/order_id:0|id": "A-1", "tpl/group:1/order_id:0|type": "order" };
    const form = toFormData(flat, wt);
    expect(Object.keys(form)).toEqual([
      "tpl/group:1/order_id:0/~id",
      "tpl/group:1/order_id:0/~type",
    ]);
    expect(Object.keys(form).map(fromFormKey)).toEqual(Object.keys(flat));
  });

  it("leaves other attributes and other nodes alone", () => {
    const flat = { "tpl/group:0/code|id": "x", "tpl/group:0/order_id:0|other": "y" };
    expect(toFormData(flat, wt)).toEqual(flat);
  });
});
