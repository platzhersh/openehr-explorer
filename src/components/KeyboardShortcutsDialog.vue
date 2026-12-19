<script setup lang="ts">
/**
 * "Keyboard shortcuts" overlay, opened with `?` or from the command palette
 * (see ADR-0039). Native modal <dialog>: inert background, Tab trapping and
 * focus restoration come from the browser + useModalDialog. The content is
 * generated from `lib/shortcuts.ts`.
 */
import { ref } from "vue";
import { useModalDialog } from "../composables/useModalDialog";
import { useShortcutsDialog } from "../composables/useShortcutsDialog";
import { isMacPlatform } from "../lib/navShortcuts";
import { keyLabel, shortcutGroups } from "../lib/shortcuts";

const { hide } = useShortcutsDialog();

const dialogRef = ref<HTMLDialogElement | null>(null);
useModalDialog(dialogRef);

const mac = isMacPlatform();
const groups = shortcutGroups();

// Every way of closing (Escape, the button, the backdrop) ends in `close`.
function close() {
  dialogRef.value?.close();
}

function onBackdropClick(event: MouseEvent) {
  if (event.target === dialogRef.value) close();
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    aria-labelledby="shortcuts-title"
    @close="hide"
    @click="onBackdropClick"
  >
    <div class="dialog-header">
      <h2 id="shortcuts-title">Keyboard shortcuts</h2>
    </div>

    <div class="dialog-body">
      <section v-for="group in groups" :key="group.title" class="group">
        <h3>{{ group.title }}</h3>
        <dl>
          <div
            v-for="entry in group.entries"
            :key="entry.keys.join('+') + entry.action"
            class="row"
          >
            <dt>
              <template v-for="(key, i) in entry.keys" :key="key">
                <span v-if="i > 0" class="sep" aria-hidden="true">{{
                  entry.either ? "/" : "+"
                }}</span>
                <kbd>{{ keyLabel(key, mac) }}</kbd>
              </template>
            </dt>
            <dd>
              {{ entry.action }}
              <span v-if="entry.context" class="context">{{ entry.context }}</span>
            </dd>
          </div>
        </dl>
      </section>
    </div>

    <div class="dialog-footer">
      <button type="button" class="btn btn-primary" autofocus @click="close">Close</button>
    </div>
  </dialog>
</template>

<style scoped>
.dialog::backdrop {
  background: rgba(0, 0, 0, 0.7);
}

.dialog {
  margin: auto;
  color: inherit;
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  width: 90%;
  max-width: 560px;
  max-height: 80vh;
  overflow: auto;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.6);
}

.dialog-header {
  padding: 20px 24px 0 24px;
}
.dialog-header h2 {
  font-size: 18px;
  font-weight: 600;
  margin: 0;
  color: var(--color-primary);
}

.dialog-body {
  padding: 8px 24px;
}

.group {
  margin-top: 12px;
}
.group h3 {
  margin: 0 0 6px;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.6px;
  text-transform: uppercase;
  color: var(--color-text-secondary);
}

dl {
  margin: 0;
}
.row {
  display: grid;
  grid-template-columns: 150px 1fr;
  gap: 12px;
  align-items: baseline;
  padding: 4px 0;
  border-bottom: 1px solid var(--color-border);
}
dt {
  margin: 0;
  white-space: nowrap;
}
dd {
  margin: 0;
  font-size: 13px;
  color: var(--color-text);
}

kbd {
  display: inline-block;
  min-width: 22px;
  padding: 1px 6px;
  border: 1px solid var(--color-border);
  border-bottom-width: 2px;
  border-radius: 4px;
  background: var(--color-surface);
  font-family: var(--font-mono);
  font-size: 11px;
  text-align: center;
  color: var(--color-text);
}
.sep {
  margin: 0 4px;
  color: var(--color-text-secondary);
  font-size: 11px;
}
.context {
  margin-left: 6px;
  font-size: 11px;
  color: var(--color-text-secondary);
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  padding: 16px 24px 20px 24px;
  margin-top: 8px;
}
</style>
