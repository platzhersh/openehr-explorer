<script setup lang="ts">
import FolderIcon from "./FolderIcon.vue";
import DocumentIcon from "./DocumentIcon.vue";
import { ref, computed } from "vue";
import CaretIcon from "./CaretIcon.vue";
import { useTreeKeyboard } from "../composables/useTreeKeyboard";
import { readableTimestamp } from "../lib/timestamps";
import type { CompositionSummary } from "../stores/ehr";

// The openEHR DIRECTORY resource is a FOLDER tree: each FOLDER has a name,
// optional nested `folders`, and `items` (OBJECT_REFs pointing at versioned
// objects — almost always COMPOSITIONs). Depth and shape are data-driven, so
// (like CompositionTree's RM walking) this stays loosely typed rather than
// mirroring a full Rust struct.
interface ObjectRef {
  id?: { value?: string };
  namespace?: string;
  type?: string;
}

interface FolderNode {
  name?: { value?: string };
  uid?: { value?: string };
  items?: ObjectRef[];
  folders?: FolderNode[];
}

const props = defineProps<{
  // Raw JSON from the backend (see `useEhrStore().directory`) — loosely
  // typed like `CompositionTree`'s `data` prop, then narrowed below.
  folder: Record<string, unknown>;
  depth: number;
  // The EHR's compositions, to name the items that point at them.
  compositions?: CompositionSummary[];
}>();

const emit = defineEmits<{
  (e: "open-item", objectRef: ObjectRef): void;
}>();

const folder = computed(() => props.folder as FolderNode);

const expanded = ref(props.depth < 2);

// Arrow-key navigation lives on the outermost folder only (see useTreeKeyboard).
const nodeEl = ref<HTMLElement | null>(null);
useTreeKeyboard(nodeEl, () => props.depth === 0);

const label = computed(() => folder.value.name?.value ?? "(unnamed folder)");
const items = computed(() => folder.value.items ?? []);
const subfolders = computed(() => folder.value.folders ?? []);
const childCount = computed(() => items.value.length + subfolders.value.length);

function toggle() {
  expanded.value = !expanded.value;
}

// A version UID is `object::system::version`; a ref may hold it or just the object part.
function objectId(uid: string): string {
  return uid.split("::")[0];
}

function itemView(objectRef: ObjectRef) {
  const id = objectRef.id?.value;
  const comp = id ? props.compositions?.find((c) => objectId(c.uid) === objectId(id)) : undefined;
  const name = comp?.name ?? comp?.template_id;
  return {
    name,
    // Tells apart compositions that share a name.
    time: name && comp?.time_committed ? readableTimestamp(comp.time_committed) : "",
    id: id ? objectId(id) : "(unknown)",
  };
}

const rows = computed(() => items.value.map((item) => ({ item, ...itemView(item) })));

function isCompositionRef(objectRef: ObjectRef): boolean {
  return objectRef.type === "COMPOSITION";
}

// Recursion re-enters through the same loosely-typed `Record<string, unknown>`
// prop (see the comment on `folder` above), so each subfolder is cast back
// down before being passed to the next level.
function asRecord(sub: FolderNode): Record<string, unknown> {
  return sub as unknown as Record<string, unknown>;
}

function onItemClick(objectRef: ObjectRef) {
  if (isCompositionRef(objectRef)) {
    emit("open-item", objectRef);
  }
}
</script>

<template>
  <div ref="nodeEl" class="dir-node" data-tree-node>
    <button type="button" class="dir-row" data-tree-row :aria-expanded="expanded" @click="toggle">
      <span class="toggle"><CaretIcon :direction="expanded ? 'down' : 'right'" :size="12" /></span>
      <FolderIcon class="folder-icon" />
      <span class="folder-label">{{ label }}</span>
      <span class="folder-meta">{{ childCount }}</span>
    </button>

    <div v-if="expanded" class="dir-children">
      <DirectoryTree
        v-for="(sub, i) in subfolders"
        :key="sub.uid?.value ?? i"
        :folder="asRecord(sub)"
        :depth="depth + 1"
        :compositions="compositions"
        @open-item="(objectRef) => emit('open-item', objectRef)"
      />
      <component
        :is="isCompositionRef(item) ? 'button' : 'div'"
        v-for="({ item, name, time, id }, i) in rows"
        :key="item.id?.value ?? i"
        v-bind="
          isCompositionRef(item)
            ? { type: 'button', 'data-tree-node': '', 'data-tree-row': '' }
            : {}
        "
        class="dir-item"
        :class="{ clickable: isCompositionRef(item) }"
        :data-tooltip="isCompositionRef(item) ? 'Open composition' : item.id?.value"
        :data-tooltip-desc="isCompositionRef(item) ? item.id?.value : undefined"
        @click.stop="onItemClick(item)"
      >
        <DocumentIcon class="item-icon" />
        <template v-if="name">
          <span class="item-name">{{ name }}</span>
          <span class="item-time">{{ time }}</span>
        </template>
        <template v-else>
          <span class="item-type">{{ item.type ?? "OBJECT_REF" }}</span>
          <span class="item-id mono">{{ id }}</span>
        </template>
      </component>
      <div v-if="childCount === 0" class="dir-empty">Empty folder</div>
    </div>
  </div>
</template>

<style scoped>
.dir-node {
  font-size: 13px;
}

.dir-row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 4px 6px;
  border: none;
  border-radius: var(--radius);
  background: none;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.dir-row:hover {
  background: var(--color-surface);
}

.toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 12px;
  color: var(--color-text-muted);
  flex-shrink: 0;
}

.folder-icon {
  flex-shrink: 0;
}

.folder-label {
  font-weight: 500;
}

.folder-meta {
  font-size: 11px;
  color: var(--color-text-muted);
}

.dir-children {
  margin-left: 16px;
  padding-left: 8px;
  border-left: 1px solid var(--color-border);
}

.dir-item {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 3px 6px;
  border: none;
  background: none;
  font: inherit;
  text-align: left;
  color: var(--color-text-secondary);
}
.dir-item.clickable {
  cursor: pointer;
}
.dir-item.clickable:hover {
  background: var(--color-surface);
  color: var(--color-text);
  border-radius: var(--radius);
}

.item-icon {
  flex-shrink: 0;
  width: 14px;
  height: 14px;
}

.item-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item-time,
.item-type {
  flex-shrink: 0;
  font-size: 11px;
  color: var(--color-text-muted);
}

.item-id.mono {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: 12px;
}

.dir-empty {
  padding: 3px 6px;
  font-size: 12px;
  color: var(--color-text-muted);
  font-style: italic;
}
</style>
