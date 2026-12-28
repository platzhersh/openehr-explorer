import { CompletionContext } from "@codemirror/autocomplete";
import { EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { aqlCompletionSource } from "./codemirror-autocomplete";

const size = { aqlPath: "/content[x]/items[at0005]", label: "Size", rmType: "DV_CODED_TEXT" };
const source = aqlCompletionSource({
  value: { templatePaths: new Map(), allTemplatePaths: [size] },
});

function complete(query: string) {
  const state = EditorState.create({ doc: query });
  const at = query.indexOf("|");
  const doc = state.update({ changes: { from: at, to: at + 1 } }).state;
  return source(new CompletionContext(doc, at, true))?.options ?? [];
}

describe("aqlCompletionSource", () => {
  it.each(["CONTAINS COMPOSITION c", "CONTAINS COMPOSITION c[openEHR-EHR-COMPOSITION.a.v1]"])(
    "offers the context template's paths after the alias of %s",
    (contains) => {
      const options = complete(`SELECT c/| FROM EHR e ${contains}`);

      expect(options[0]).toMatchObject({ label: "Size", apply: "content[x]/items[at0005]" });
      expect(options.map((o) => o.label)).toContain("uid/value");
    },
  );

  it("offers no composition paths for an EHR alias", () => {
    const labels = complete("SELECT e/| FROM EHR e").map((o) => o.label);

    expect(labels).toContain("ehr_id/value");
    expect(labels).not.toContain("Size");
  });
});
