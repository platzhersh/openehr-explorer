// openehr-aql-editor: the AQL editor of openEHR Explorer as a framework-free
// CodeMirror 6 component. The implementation lives in src/lib/aql of the app
// repository (so the desktop app and this package can't drift); this file is
// the public surface.

import { EditorView } from "@codemirror/view";
import { EditorState } from "@codemirror/state";
import { aqlEditorExtensions } from "../../../src/lib/aql/editorExtensions";
import type { AqlCompletionConfig } from "../../../src/lib/aql/codemirror-autocomplete";
import {
  buildArchetypePathMap,
  extractAqlPathIndex,
  type AqlPathEntry,
} from "../../../src/lib/aql/aqlPathIndex";
import { formatAql } from "../../../src/lib/aql/formatter";

export { aql, AQL_KEYWORDS } from "../../../src/lib/aql/codemirror-aql";
export { aqlAutocomplete } from "../../../src/lib/aql/codemirror-autocomplete";
export type { AqlCompletionConfig } from "../../../src/lib/aql/codemirror-autocomplete";
export {
  aqlEditorExtensions,
  aqlDarkTheme,
  aqlHighlightStyle,
} from "../../../src/lib/aql/editorExtensions";
export type { AqlEditorExtensionsOptions } from "../../../src/lib/aql/editorExtensions";
export {
  extractAqlPathIndex,
  buildArchetypePathMap,
  type AqlPathEntry,
} from "../../../src/lib/aql/aqlPathIndex";
export { formatAql } from "../../../src/lib/aql/formatter";
export { parseAliases } from "../../../src/lib/aql/aliasParser";

export interface AqlEditorOptions {
  /** Initial AQL text. */
  value?: string;
  /** Syntax-highlighted but not editable. */
  readOnly?: boolean;
  /** Called with the full text after every edit. */
  onChange?: (value: string) => void;
  /** Called on Ctrl/Cmd+Enter. */
  onExecute?: () => void;
  /** Web Templates (the JSON from `GET /definition/template/adl1.4/{id}` with
   *  `Accept: application/openehr.wt+json`) to complete archetype paths from. */
  webTemplates?: Record<string, unknown>[];
}

export interface AqlEditor {
  readonly view: EditorView;
  getValue(): string;
  setValue(text: string): void;
  /** Re-indent and normalise keywords (also bound to Shift+Alt+F). */
  format(): void;
  /** Replace the templates used for path completion. */
  setWebTemplates(templates: Record<string, unknown>[]): void;
  focus(): void;
  destroy(): void;
}

/** Mount an AQL editor (syntax highlighting, completion, formatting) in `parent`. */
export function createAqlEditor(parent: HTMLElement, options: AqlEditorOptions = {}): AqlEditor {
  const completionConfig: { value: AqlCompletionConfig } = {
    value: { templatePaths: new Map(), allTemplatePaths: [] },
  };

  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: options.value ?? "",
      extensions: aqlEditorExtensions({
        completionConfig,
        readOnly: options.readOnly,
        onChange: options.onChange,
        onExecute: options.onExecute,
        // No format shortcut on a read-only document.
        onFormat: options.readOnly ? undefined : () => editor.format(),
      }),
    }),
  });

  const editor: AqlEditor = {
    view,
    getValue: () => view.state.doc.toString(),
    setValue(text) {
      if (view.state.doc.toString() === text) return;
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    },
    format() {
      editor.setValue(formatAql(editor.getValue()));
    },
    setWebTemplates(templates) {
      const all: AqlPathEntry[] = [];
      const byArchetype = new Map<string, AqlPathEntry[]>();
      for (const template of templates) {
        all.push(...extractAqlPathIndex(template));
        for (const [archetype, entries] of buildArchetypePathMap(template)) {
          const merged = byArchetype.get(archetype) ?? [];
          const seen = new Set(merged.map((e) => e.aqlPath));
          merged.push(...entries.filter((e) => !seen.has(e.aqlPath)));
          byArchetype.set(archetype, merged);
        }
      }
      completionConfig.value = { templatePaths: byArchetype, allTemplatePaths: all };
    },
    focus: () => view.focus(),
    destroy: () => view.destroy(),
  };

  if (options.webTemplates) editor.setWebTemplates(options.webTemplates);
  return editor;
}
