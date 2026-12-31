import { ref, onMounted, onBeforeUnmount, type Ref } from "vue";
import { EditorView } from "@codemirror/view";
import { EditorState } from "@codemirror/state";
import { aqlEditorExtensions } from "../lib/aql/editorExtensions";
import type { AqlCompletionConfig } from "../lib/aql/codemirror-autocomplete";

export interface UseCodeMirrorOptions {
  initialValue?: string;
  onExecute?: () => void;
  onChange?: (value: string) => void;
  onFormat?: () => void;
  completionConfig: { value: AqlCompletionConfig };
  /** Syntax-highlighted but not editable (text stays selectable/copyable). */
  readOnly?: boolean;
}

export function useCodeMirror(container: Ref<HTMLElement | null>, options: UseCodeMirrorOptions) {
  const view = ref<EditorView | null>(null);

  function getValue(): string {
    return view.value?.state.doc.toString() ?? "";
  }

  function setValue(text: string): void {
    if (view.value && view.value.state.doc.toString() !== text) {
      view.value.dispatch({
        changes: { from: 0, to: view.value.state.doc.length, insert: text },
      });
    }
  }

  function focus(): void {
    view.value?.focus();
  }

  onMounted(() => {
    if (!container.value) return;
    view.value = new EditorView({
      state: EditorState.create({
        doc: options.initialValue ?? "",
        extensions: aqlEditorExtensions(options),
      }),
      parent: container.value,
    });
  });

  onBeforeUnmount(() => {
    view.value?.destroy();
    view.value = null;
  });

  return { view, getValue, setValue, focus };
}
