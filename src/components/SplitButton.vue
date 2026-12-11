<script setup lang="ts">
// A primary action with an arrow that opens a menu of variants, like GitHub's
// "Enable auto-merge" button. Clicking the label does the default thing; the
// arrow lists alternatives (here: sandbox presets for "Add Server").
import { onBeforeUnmount, ref, watch } from "vue";
import CaretIcon from "./CaretIcon.vue";

export interface SplitButtonItem {
  id: string;
  label: string;
  description?: string;
}

defineProps<{
  items: SplitButtonItem[];
  /** Accessible name of the arrow button. */
  menuLabel: string;
  /** `data-tour` hook for the feature tour, applied to the main button. */
  tourId?: string;
}>();

const emit = defineEmits<{
  primary: [];
  select: [id: string];
}>();

const open = ref(false);
const root = ref<HTMLElement | null>(null);
const toggle = ref<HTMLButtonElement | null>(null);

function onDocumentPointer(event: Event) {
  if (root.value && !root.value.contains(event.target as Node)) open.value = false;
}

function onKeydown(event: KeyboardEvent) {
  if (event.key !== "Escape") return;
  open.value = false;
  toggle.value?.focus();
}

watch(open, (isOpen) => {
  const method = isOpen ? "addEventListener" : "removeEventListener";
  document[method]("pointerdown", onDocumentPointer);
});
onBeforeUnmount(() => document.removeEventListener("pointerdown", onDocumentPointer));

function choose(id: string) {
  open.value = false;
  emit("select", id);
}
</script>

<template>
  <div ref="root" class="split-button" @keydown="onKeydown">
    <button
      type="button"
      class="btn btn-primary split-main"
      :data-tour="tourId"
      @click="emit('primary')"
    >
      <slot />
    </button>
    <button
      ref="toggle"
      type="button"
      class="btn btn-primary split-toggle"
      aria-haspopup="menu"
      :aria-expanded="open"
      :aria-label="menuLabel"
      @click="open = !open"
    >
      <CaretIcon direction="down" />
    </button>
    <ul v-if="open" class="split-menu" role="menu">
      <li v-for="item in items" :key="item.id" role="presentation">
        <button type="button" role="menuitem" class="split-item" @click="choose(item.id)">
          <strong>{{ item.label }}</strong>
          <span v-if="item.description">{{ item.description }}</span>
        </button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.split-button {
  position: relative;
  display: inline-flex;
}
.split-main {
  border-top-right-radius: 0;
  border-bottom-right-radius: 0;
}
.split-toggle {
  padding: 6px 8px;
  border-left-color: var(--color-bg);
  border-top-left-radius: 0;
  border-bottom-left-radius: 0;
}
.split-menu {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 20;
  min-width: 280px;
  margin: 0;
  padding: 4px;
  list-style: none;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
}
.split-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  padding: 8px 10px;
  text-align: left;
  background: none;
  border: none;
  border-radius: var(--radius);
  color: var(--color-text);
  font: inherit;
  cursor: pointer;
}
.split-item:hover,
.split-item:focus-visible {
  background: var(--color-surface-hover);
}
.split-item span {
  font-size: 12px;
  color: var(--color-text-secondary);
}
</style>
