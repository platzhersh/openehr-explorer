<script setup lang="ts">
import FolderIcon from "./FolderIcon.vue";
import DocumentIcon from "./DocumentIcon.vue";
import { inject, ref } from "vue";
import type { CompositionOption, DirectoryMutations, EditableFolder } from "../lib/directoryEdit";
import { DIRECTORY_MUTATIONS_KEY } from "../lib/directoryEdit";
import DirectoryAddItemModal from "./DirectoryAddItemModal.vue";
import CaretIcon from "./CaretIcon.vue";

// Editable counterpart to DirectoryTree.vue — same FOLDER/OBJECT_REF
// recursion, but bound to plain-field inputs instead of rendering the RM
// JSON read-only.
//
// `folder` is read-only here: every edit is applied by the component that
// owns the tree (injected as `DIRECTORY_MUTATIONS_KEY`), addressed by
// `path` — see the comment on that key in src/lib/directoryEdit.ts for why
// (writing straight into a prop, at any depth of this recursion, would tie
// the edit to whichever component happens to be holding it rather than the
// single tree the owner serializes on Save).
const props = defineProps<{
  folder: EditableFolder;
  /** Indices into `folders[]` from the tree root down to this folder. */
  path: readonly number[];
  depth: number;
  /** The root folder can't remove itself — the "remove" button is hidden
   *  for it, and it's the only node that gets archetype_details on save. */
  isRoot?: boolean;
  availableCompositions: CompositionOption[];
}>();

// A no-op fallback keeps this component inert (rather than throwing) when
// rendered without a real provider — e.g. a Storybook story with no
// decorator wired up.
const noopMutations: DirectoryMutations = {
  renameFolder: () => {},
  renameItemId: () => {},
  addSubfolder: () => {},
  addItem: () => {},
  removeSubfolder: () => {},
  removeItem: () => {},
};
const mutations = inject(DIRECTORY_MUTATIONS_KEY, noopMutations);

const expanded = ref(true);
const showAddItemModal = ref(false);

function toggle() {
  expanded.value = !expanded.value;
}

function inputValue(event: Event): string {
  return (event.target as HTMLInputElement).value;
}

function handleRenameFolder(event: Event) {
  mutations.renameFolder(props.path, inputValue(event));
}

function handleRenameItem(key: string, event: Event) {
  mutations.renameItemId(props.path, key, inputValue(event));
}

function handleAddSubfolder() {
  mutations.addSubfolder(props.path);
  expanded.value = true;
}

function handleAddItem(item: { id: string; type: string; namespace: string; idScheme: string }) {
  mutations.addItem(props.path, item.id, item.type, item.namespace, item.idScheme);
}

function handleRemoveItem(key: string) {
  mutations.removeItem(props.path, key);
}

// This folder removing itself from its own parent — the parent's path is
// this folder's path minus its own trailing index.
function handleRemoveSelf() {
  mutations.removeSubfolder(props.path.slice(0, -1), props.folder.key);
}

function compositionLabel(uid: string): string {
  return props.availableCompositions.find((c) => c.uid === uid)?.label ?? uid;
}
</script>

<template>
  <div class="dir-edit-node">
    <div class="dir-edit-row">
      <button
        type="button"
        class="toggle"
        :aria-expanded="expanded"
        :aria-label="`${expanded ? 'Collapse' : 'Expand'} folder ${folder.name}`"
        @click="toggle"
      >
        <CaretIcon :direction="expanded ? 'down' : 'right'" :size="12" />
      </button>
      <FolderIcon class="folder-icon" />
      <input
        :value="folder.name"
        type="text"
        class="folder-name-input"
        placeholder="Folder name"
        :aria-label="`Folder name (depth ${depth})`"
        @input="handleRenameFolder"
      />
      <button
        v-if="!isRoot"
        type="button"
        class="btn-icon-remove"
        aria-label="Remove this folder"
        data-tooltip="Remove this folder"
        @click="handleRemoveSelf"
      >
        ✕
      </button>
    </div>

    <div v-if="expanded" class="dir-edit-children">
      <DirectoryTreeEditor
        v-for="(sub, i) in folder.folders"
        :key="sub.key"
        :folder="sub"
        :path="[...path, i]"
        :depth="depth + 1"
        :available-compositions="availableCompositions"
      />

      <div v-for="item in folder.items" :key="item.key" class="dir-edit-item">
        <DocumentIcon class="item-icon" />
        <span class="item-type">{{ item.type }}</span>
        <input
          :value="item.id"
          type="text"
          class="item-id-input mono"
          placeholder="Reference ID"
          aria-label="Reference ID"
          :data-tooltip="compositionLabel(item.id)"
          @input="handleRenameItem(item.key, $event)"
        />
        <button
          type="button"
          class="btn-icon-remove"
          aria-label="Remove item"
          data-tooltip="Remove item"
          @click="handleRemoveItem(item.key)"
        >
          ✕
        </button>
      </div>

      <div class="dir-edit-actions">
        <button type="button" class="btn btn-sm" @click="handleAddSubfolder">+ Subfolder</button>
        <button type="button" class="btn btn-sm" @click="showAddItemModal = true">
          + Item reference
        </button>
      </div>
    </div>

    <DirectoryAddItemModal
      :open="showAddItemModal"
      :available-compositions="availableCompositions"
      @close="showAddItemModal = false"
      @add="handleAddItem"
    />
  </div>
</template>

<style scoped>
.dir-edit-node {
  font-size: 13px;
}

.dir-edit-row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 4px 6px;
}

.toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 20px;
  padding: 0;
  color: var(--color-text-muted);
  flex-shrink: 0;
  border: none;
  background: none;
  cursor: pointer;
}

.folder-icon {
  flex-shrink: 0;
}

.folder-name-input {
  flex: 1;
  min-width: 0;
  padding: 3px 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  background: var(--color-bg);
  color: inherit;
  font: inherit;
  font-weight: 500;
}
.folder-name-input:focus {
  border-color: var(--color-primary);
}

.dir-edit-children {
  margin-left: 16px;
  padding-left: 8px;
  border-left: 1px solid var(--color-border);
}

.dir-edit-item {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 3px 6px 3px 22px;
}

.item-icon {
  flex-shrink: 0;
  width: 14px;
  height: 14px;
}

.item-type {
  font-size: 11px;
  color: var(--color-text-muted);
  flex-shrink: 0;
}

.item-id-input {
  flex: 1;
  min-width: 0;
  padding: 3px 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  background: var(--color-bg);
  color: inherit;
  font-size: 12px;
}
.item-id-input:focus {
  border-color: var(--color-primary);
}
.item-id-input.mono {
  font-family: var(--font-mono);
}

.btn-icon-remove {
  flex-shrink: 0;
  width: 20px;
  height: 20px;
  border: none;
  background: none;
  color: var(--color-error);
  cursor: pointer;
  border-radius: var(--radius);
  font-size: 12px;
  line-height: 1;
}
.btn-icon-remove:hover {
  color: var(--color-error);
  background: rgba(255, 90, 90, 0.1);
}

.dir-edit-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px;
  flex-wrap: wrap;
}
</style>
