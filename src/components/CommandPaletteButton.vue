<script setup lang="ts">
/**
 * Sidebar entry point for the command palette: looks like a search field and
 * shows the Ctrl/Cmd+K shortcut, so the palette is discoverable without
 * already knowing the key.
 */
import { isMacPlatform } from "../lib/navShortcuts";

defineEmits<{ open: [] }>();
defineProps<{ collapsed?: boolean }>();

const shortcut = isMacPlatform() ? "⌘K" : "Ctrl+K";
</script>

<template>
  <div class="palette-trigger" :class="{ collapsed }" data-tour="command-palette">
    <button
      type="button"
      class="palette-trigger-btn"
      :aria-label="`Quick actions (${shortcut})`"
      data-tooltip="Quick actions"
      data-tooltip-desc="Jump to any page or action"
      data-tooltip-keys="Mod+K"
      data-tooltip-placement="right"
      @click="$emit('open')"
    >
      <svg width="14" height="14" viewBox="0 0 20 20" fill="none" aria-hidden="true">
        <circle cx="9" cy="9" r="5.5" stroke="currentColor" stroke-width="1.5" />
        <path
          d="M13.5 13.5L17 17"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
        />
      </svg>
      <span v-if="!collapsed" class="palette-trigger-label">Quick actions</span>
      <kbd v-if="!collapsed" class="palette-trigger-kbd" aria-hidden="true">{{ shortcut }}</kbd>
    </button>
  </div>
</template>

<style scoped>
.palette-trigger {
  padding: 12px 16px 0;
}

.palette-trigger.collapsed {
  padding: 12px 8px 0;
}
.palette-trigger.collapsed .palette-trigger-btn {
  justify-content: center;
  padding: 7px 0;
}

.palette-trigger-btn {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 10px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  color: var(--color-text-secondary);
  font-family: var(--font-sans);
  font-size: 13px;
  cursor: pointer;
}

.palette-trigger-btn:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.palette-trigger-btn:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 1px;
}

.palette-trigger-label {
  flex: 1;
  text-align: left;
}

.palette-trigger-kbd {
  font-family: var(--font-mono);
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  color: var(--color-text-secondary);
}
</style>
