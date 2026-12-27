import { describe, expect, it } from "vitest";
import { compactWebTemplateTree } from "./webtemplateCompact";
import { extractFlatPaths } from "./webtemplate";

type Node = Record<string, unknown> & { id: string; children?: Node[] };

const node = (id: string, rmType: string, extra: object = {}, children?: Node[]): Node => ({
  id,
  rmType,
  min: 0,
  max: 1,
  ...extra,
  ...(children ? { children } : {}),
});

// An element the way EHRbase 2.7.0 lists it, with its RM attributes.
const element = (id: string, value: Node, extra: object = {}): Node =>
  node(id, "ELEMENT", { nodeId: "at0001", ...extra }, [
    value,
    node("null_flavour", "DV_CODED_TEXT"),
    node("name", "DV_TEXT", { min: 1 }),
    node("feeder_audit", "FEEDER_AUDIT"),
  ]);

const text = (extra: object = {}) =>
  node("value", "DV_TEXT", { nodeId: "at0001", min: 1, ...extra });

const composition = (children: Node[]) =>
  node("visit", "COMPOSITION", { nodeId: "openEHR-EHR-COMPOSITION.visit.v1" }, children);

const entry = (children: Node[]) => node("entry", "EVALUATION", { nodeId: "openEHR-x" }, children);

const tree = (id: string, children: Node[]) =>
  node(id, "ITEM_TREE", { nodeId: "at0002" }, children);

const ids = (n: Node, prefix = ""): string[] => {
  const path = `${prefix}${n.id}`;
  return [path, ...(n.children ?? []).flatMap((child) => ids(child, `${path}/`))];
};

describe("compactWebTemplateTree", () => {
  it("drops structure and element levels and optional RM attributes", () => {
    const compact = compactWebTemplateTree(
      composition([
        entry([
          tree("item_tree", [element("comment", text(), { max: -1 })]),
          tree("item_tree2", [element("comment", text())]),
          node("archetype_node_id", "STRING", { min: 1 }),
          node("links", "LINK", { max: -1 }),
          node("language", "CODE_PHRASE", { min: 1, inContext: true }),
        ]),
      ]),
    );
    expect(ids(compact)).toEqual([
      "visit",
      "visit/entry",
      "visit/entry/comment",
      "visit/entry/comment2",
      "visit/entry/language",
    ]);
    // The value takes over the element's cardinality.
    expect(compact.children![0].children![0]).toMatchObject({
      rmType: "DV_TEXT",
      min: 0,
      max: -1,
    });
  });

  it("moves a coded text's codes up from defining_code", () => {
    const inputs = [{ suffix: "code", list: [{ value: "at0011" }] }];
    const coded = node("value", "DV_CODED_TEXT", { nodeId: "at0001" }, [
      node("defining_code", "CODE_PHRASE", { min: 1, inputs }),
    ]);
    const compact = compactWebTemplateTree(
      composition([entry([tree("tree", [element("size", coded)])])]),
    );
    const size = compact.children![0].children![0];
    expect(size).toMatchObject({ id: "size", inputs });
    expect(size.children).toBeUndefined();
  });

  it("folds away a single event, but not a repeating one", () => {
    const observation = (max: number) =>
      composition([
        entry([
          node("history", "HISTORY", { nodeId: "at0001" }, [
            node("any_event", "EVENT", { nodeId: "at0002", max }, [
              tree("data", [element("weight", text())]),
            ]),
          ]),
        ]),
      ]);
    expect(ids(compactWebTemplateTree(observation(1)))).toContain("visit/entry/weight");
    expect(ids(compactWebTemplateTree(observation(-1)))).toContain("visit/entry/any_event/weight");
  });

  it("keeps the first ISM transition of an action", () => {
    const transition = (code: string) =>
      node("ism_transition", "ISM_TRANSITION", { min: 1, nodeId: code });
    const compact = compactWebTemplateTree(
      composition([entry([transition("at0001"), transition("at0002"), tree("t", [])])]),
    );
    expect(ids(compact)).toEqual(["visit", "visit/entry", "visit/entry/ism_transition"]);
  });

  it("leaves an already compact tree alone", () => {
    const compact = composition([entry([node("comment", "DV_TEXT", { nodeId: "at0001" })])]);
    expect(compactWebTemplateTree(compact)).toBe(compact);
  });

  it("gives the FLAT path list the compact paths", () => {
    const webTemplate = {
      tree: composition([entry([tree("item_tree", [element("comment", text())])])]),
    };
    expect(extractFlatPaths(webTemplate)).toEqual(["visit/entry/comment"]);
  });
});
