<script setup lang="ts">
import { showTooltipNow } from "../lib/tooltipControl";

/**
 * InfoTip — a "?" button whose tooltip holds an explanation that doesn't need
 * to sit on the page. The tooltip itself is AppTooltip's (ADR-0040).
 */
defineProps<{
  /** Accessible name and tooltip heading, e.g. "About the User-Agent". */
  label: string;
  /** The explanation. */
  text: string;
}>();
</script>

<template>
  <button
    type="button"
    class="info-tip"
    :aria-label="label"
    :data-tooltip="label"
    :data-tooltip-desc="text"
    @click="showTooltipNow($event.currentTarget as HTMLElement)"
  >
    ?
  </button>
</template>

<style scoped>
.info-tip {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border: 1px solid var(--color-border);
  border-radius: 50%;
  background: none;
  color: var(--color-text-muted);
  font: 600 11px var(--font-sans);
  cursor: help;
}
.info-tip:hover,
.info-tip:focus-visible {
  color: var(--color-primary);
  border-color: var(--color-primary);
}
</style>
