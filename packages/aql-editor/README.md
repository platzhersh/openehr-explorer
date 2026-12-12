# openehr-aql-editor

The AQL editor of [openEHR Explorer](https://openehr-explorer.dev) as a framework-free
[CodeMirror 6](https://codemirror.net) component: syntax highlighting for the openEHR Archetype Query
Language, keyword / alias / path completion, and a formatter.

Try it online: **<https://openehr-explorer.dev/editor.html>**

```bash
npm install openehr-aql-editor
```

## Usage

```ts
import { createAqlEditor } from "openehr-aql-editor";

const editor = createAqlEditor(document.getElementById("editor")!, {
  value: "SELECT e/ehr_id/value FROM EHR e LIMIT 10",
  onChange: (aql) => console.log(aql),
  onExecute: () => run(editor.getValue()), // Ctrl/Cmd+Enter
});

editor.format(); // also Shift+Alt+F
editor.setValue("SELECT …");
editor.destroy();
```

The container needs a height (the editor fills it and scrolls inside).

### Archetype path completion

Pass Web Templates (the JSON your CDR returns for `Accept: application/openehr.wt+json`) and `alias/`
completes paths from the template, including archetype-bound aliases such as
`o[openEHR-EHR-OBSERVATION.blood_pressure.v2]`:

```ts
editor.setWebTemplates([webTemplateJson]);
```

Without templates you still get keywords, RM types and the static EHR / COMPOSITION paths.

### API

| Export | |
|---|---|
| `createAqlEditor(parent, options)` | Mounts an editor and returns `{ view, getValue, setValue, format, setWebTemplates, focus, destroy }`. Options: `value`, `readOnly`, `onChange`, `onExecute`, `webTemplates`. |
| `formatAql(text)` | The formatter on its own (pure string to string). |
| `aqlEditorExtensions(options)`, `aql()`, `aqlAutocomplete(config)`, `aqlDarkTheme`, `aqlHighlightStyle` | The CodeMirror pieces, to build your own `EditorView`. |
| `extractAqlPathIndex(wt)`, `buildArchetypePathMap(wt)`, `parseAliases(aql)` | Template path index and alias parsing. |
| `AQL_KEYWORDS` | The keyword list. |

`@codemirror/*` are regular dependencies, so a CodeMirror 6 app can dedupe them. ESM only.

### Theming

The built-in theme is dark and reads CSS custom properties, with these fallbacks:

```css
--color-bg: #1a1a2e;            --color-text: #e0e0e0;
--color-bg-secondary: #16213e;  --color-text-secondary: #b4bedb;
--color-primary: #64ffda;       --color-text-muted: #9aa6c6;
--color-success: #6bff8e;       --color-warning: #ffd93d;
--color-error: #ff7b7b;
```

Set them on the container (or any ancestor) to re-colour the editor. For a light theme, build your own
`EditorView` from the exported pieces.

## Source and releases

The implementation lives in [`src/lib/aql`](https://github.com/platzhersh/openehr-explorer/tree/main/src/lib/aql)
of the openEHR Explorer repository, so the desktop app and this package use the same code. The package is
versioned on its own and released with `aql-editor-vX.Y.Z` tags. Apache-2.0.
