import { EditorView, keymap, drawSelection } from "@codemirror/view";
import { EditorState, Prec, type Extension } from "@codemirror/state";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { completionKeymap } from "@codemirror/autocomplete";
import { syntaxHighlighting, HighlightStyle, bracketMatching } from "@codemirror/language";
import { tags } from "@lezer/highlight";
import { aql } from "./codemirror-aql";
import { aqlAutocomplete, type AqlCompletionConfig } from "./codemirror-autocomplete";

// Framework-free CodeMirror setup for the AQL editor. Shared by the Vue
// composable (src/composables/useCodeMirror.ts) and the standalone
// `openehr-aql-editor` package (packages/aql-editor). Colours are CSS custom
// properties with the app's dark palette as fallback, so the editor looks right
// without tokens.css and can be re-themed by setting the variables.

/**
 * Dark theme for CodeMirror matching the app's color scheme
 */
export const aqlDarkTheme = EditorView.theme(
  {
    "&": {
      backgroundColor: "var(--color-bg, #1a1a2e)",
      color: "var(--color-text, #e0e0e0)",
      height: "100%",
    },
    ".cm-content": {
      caretColor: "var(--color-text, #e0e0e0)",
      fontFamily: "'JetBrains Mono', 'Fira Code', 'Cascadia Code', monospace",
      fontSize: "13px",
      padding: "12px 0",
    },
    ".cm-cursor": {
      borderLeftColor: "var(--color-text, #e0e0e0)",
    },
    // --color-surface is nearly identical to --color-bg, so selections were
    // invisible. Use a primary-tinted highlight; brighter when focused.
    ".cm-selectionBackground, ::selection": {
      backgroundColor: "rgba(100, 255, 218, 0.18) !important",
    },
    "&.cm-focused .cm-selectionBackground, &.cm-focused ::selection": {
      backgroundColor: "rgba(100, 255, 218, 0.35) !important",
    },
    ".cm-activeLine": {
      backgroundColor: "rgba(255, 255, 255, 0.03)",
    },
    ".cm-gutters": {
      backgroundColor: "var(--color-bg-secondary, #16213e)",
      color: "var(--color-text-muted, #9aa6c6)",
      border: "none",
      fontSize: "12px",
    },
    ".cm-activeLineGutter": {
      backgroundColor: "rgba(255, 255, 255, 0.05)",
    },
    ".cm-lineNumbers .cm-gutterElement": {
      padding: "0 8px",
    },
  },
  { dark: true },
);

/**
 * Syntax highlighting tuned for the app's dark theme.
 *
 * @codemirror/language's `defaultHighlightStyle` uses colors chosen for a
 * light background (dark, low-saturation blues/reds/greens), which read as
 * muddy or low-contrast against `--color-bg` (#1a1a2e). This style reuses
 * the app's palette where it already has a matching hue (comments, numbers,
 * operators) and adds a few extra hues for tokens the palette has no
 * dedicated color for (keywords, strings, builtin functions), picked to
 * stay legible and distinct from each other on the dark background.
 */
export const aqlHighlightStyle = HighlightStyle.define([
  { tag: tags.keyword, color: "#c792ea" },
  { tag: [tags.atom, tags.bool], color: "var(--color-primary, #64ffda)" },
  { tag: tags.null, color: "var(--color-text-secondary, #b4bedb)", fontStyle: "italic" },
  { tag: [tags.number, tags.literal], color: "var(--color-success, #6bff8e)" },
  { tag: [tags.string, tags.special(tags.string), tags.deleted], color: "#e2a468" },
  { tag: [tags.typeName, tags.className], color: "var(--color-primary, #64ffda)" },
  { tag: tags.standard(tags.name), color: "#7cc6ff" },
  { tag: tags.special(tags.name), color: "var(--color-warning, #ffd93d)" },
  { tag: tags.name, color: "var(--color-text, #e0e0e0)" },
  {
    tag: [tags.operator, tags.punctuation, tags.paren, tags.brace, tags.squareBracket],
    color: "var(--color-text-secondary, #b4bedb)",
  },
  {
    tag: [tags.comment, tags.meta],
    color: "var(--color-text-muted, #9aa6c6)",
    fontStyle: "italic",
  },
  { tag: tags.invalid, color: "var(--color-error, #ff7b7b)" },
]);

export interface AqlEditorExtensionsOptions {
  completionConfig: { value: AqlCompletionConfig };
  onExecute?: () => void;
  onChange?: (value: string) => void;
  onFormat?: () => void;
  /** Syntax-highlighted but not editable (text stays selectable/copyable). */
  readOnly?: boolean;
}

export function aqlEditorExtensions(options: AqlEditorExtensionsOptions): Extension[] {
  const extensions: Extension[] = [
    aql(),
    aqlAutocomplete(options.completionConfig),
    history(),
    // Render selection as CodeMirror layers so .cm-selectionBackground
    // styles apply (the browser's native selection is hidden).
    drawSelection(),
    syntaxHighlighting(aqlHighlightStyle),
    bracketMatching(),
    EditorView.lineWrapping,
    aqlDarkTheme,
    EditorState.readOnly.of(options.readOnly ?? false),
    // Also drop contenteditable so browsers/assistive tech don't treat it as
    // editable; tabindex keeps it focusable for keyboard selection/copy.
    ...(options.readOnly
      ? [EditorView.editable.of(false), EditorView.contentAttributes.of({ tabindex: "0" })]
      : []),
    // completionKeymap must come first so Enter/Escape/Arrow keys accept or
    // navigate an open suggestion popup before falling through to the
    // default editing bindings (e.g. Enter inserting a newline).
    keymap.of([...completionKeymap, ...defaultKeymap, ...historyKeymap]),
    EditorView.updateListener.of((update) => {
      if (update.docChanged && options.onChange) {
        options.onChange(update.state.doc.toString());
      }
    }),
  ];

  const customKeys = [];
  // Cmd+Enter on macOS, Ctrl+Enter elsewhere ("Mod"). Custom keys get highest
  // precedence below because defaultKeymap binds Mod-Enter to insertBlankLine.
  if (options.onExecute) {
    const executeHandler = options.onExecute;
    customKeys.push({
      key: "Mod-Enter",
      run: () => {
        executeHandler();
        return true;
      },
    });
  }
  // Shift+Alt+F for format (VS Code style)
  if (options.onFormat) {
    const formatHandler = options.onFormat;
    customKeys.push({
      key: "Shift-Alt-f",
      run: () => {
        formatHandler();
        return true;
      },
    });
  }
  if (customKeys.length > 0) extensions.push(Prec.highest(keymap.of(customKeys)));
  return extensions;
}
