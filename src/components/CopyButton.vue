<script setup lang="ts">
// Reusable icon-only copy-to-clipboard button — see OEH-37. Originally built
// inline in JsonViewer.vue (ADR-0021); extracted here so every "Copy"/"copy"
// text button in the app can move to the same icon + "copied" checkmark
// pattern instead of reimplementing it. Shows a small tooltip on hover
// ("Copy to clipboard" or the custom `title`); after a click it swaps to a
// "Copied!" tooltip and a checkmark icon, both reverting a couple seconds
// later.
import { ref } from "vue";

const props = withDefaults(
  defineProps<{
    /**
     * The text copied to the clipboard on click. A function is evaluated only
     * on click (for large payloads); returning `null` copies nothing.
     */
    text: string | (() => string | null);
    /** Tooltip/aria-label shown before copying. */
    title?: string;
    /** `sm` fits inline in dense rows (list items, table cells); `md` matches a toolbar `.btn.btn-sm`. */
    size?: "sm" | "md";
    /** `ghost` has no border/background, for inline row use; `bordered` looks like a toolbar button. */
    variant?: "ghost" | "bordered";
  }>(),
  {
    title: "Copy to clipboard",
    size: "sm",
    variant: "ghost",
  },
);

const emit = defineEmits<{
  /** Fired after the text was written to the clipboard. */
  copied: [];
}>();

const copied = ref(false);
let resetTimer: ReturnType<typeof setTimeout> | undefined;

async function copy() {
  const text = typeof props.text === "function" ? props.text() : props.text;
  if (text === null) return;
  await navigator.clipboard.writeText(text);
  copied.value = true;
  emit("copied");
  clearTimeout(resetTimer);
  resetTimer = setTimeout(() => (copied.value = false), 2000);
}
</script>

<template>
  <span class="copy-icon-wrap">
    <button
      type="button"
      class="copy-icon-btn"
      :class="[`size-${size}`, `variant-${variant}`, { copied }]"
      :aria-label="copied ? 'Copied' : title"
      @click.stop="copy"
    >
      <svg
        v-if="!copied"
        viewBox="0 0 16 16"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-hidden="true"
      >
        <rect x="5" y="5" width="9" height="9" rx="1.5" stroke="currentColor" stroke-width="1.3" />
        <path
          d="M3.5 10.5h-1a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h7a1 1 0 0 1 1 1v1"
          stroke="currentColor"
          stroke-width="1.3"
        />
      </svg>
      <svg
        v-else
        viewBox="0 0 16 16"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-hidden="true"
      >
        <path
          d="M3 8.5l3 3 7-7"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </button>
    <span class="copy-tooltip" :class="{ show: copied }" aria-hidden="true">
      {{ copied ? "Copied!" : title }}
    </span>
  </span>
</template>

<style scoped>
.copy-icon-wrap {
  position: relative;
  display: inline-flex;
}

.copy-tooltip {
  position: absolute;
  top: calc(100% + 6px);
  left: 50%;
  transform: translateX(-50%) translateY(-2px);
  padding: 4px 8px;
  border-radius: 6px;
  background: var(--color-bg-secondary);
  border: 1px solid var(--color-border);
  color: var(--color-text);
  font-size: 11px;
  font-weight: 500;
  line-height: 1.4;
  white-space: nowrap;
  pointer-events: none;
  opacity: 0;
  visibility: hidden;
  transition:
    opacity 0.12s ease,
    transform 0.12s ease,
    visibility 0.12s;
  z-index: 20;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.35);
}

.copy-icon-wrap:hover .copy-tooltip,
.copy-icon-wrap:focus-within .copy-tooltip,
.copy-tooltip.show {
  opacity: 1;
  visibility: visible;
  transform: translateX(-50%) translateY(0);
}

.copy-tooltip.show {
  color: var(--color-success);
  border-color: var(--color-success);
}

.copy-icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  padding: 0;
  cursor: pointer;
  transition:
    color 0.15s,
    background-color 0.15s,
    border-color 0.15s;
  color: var(--color-text-muted);
}
.copy-icon-btn svg {
  width: 100%;
  height: 100%;
}

.copy-icon-btn.size-sm {
  width: 20px;
  height: 20px;
}
.copy-icon-btn.size-sm svg {
  width: 12px;
  height: 12px;
}
.copy-icon-btn.size-md {
  width: 26px;
  height: 26px;
}
.copy-icon-btn.size-md svg {
  width: 14px;
  height: 14px;
}

.copy-icon-btn.variant-ghost {
  border: none;
  background: none;
  border-radius: 3px;
}
.copy-icon-btn.variant-ghost:hover {
  color: var(--color-primary);
  background: var(--color-surface);
}

.copy-icon-btn.variant-bordered {
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  background: var(--color-surface);
}
.copy-icon-btn.variant-bordered:hover {
  color: var(--color-primary);
  border-color: var(--color-primary-dim);
  background: var(--color-surface-hover);
}

.copy-icon-btn.copied {
  color: var(--color-success);
}
.copy-icon-btn.variant-bordered.copied {
  border-color: var(--color-success);
}
</style>
