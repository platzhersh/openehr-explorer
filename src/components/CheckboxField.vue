<script setup lang="ts">
/**
 * CheckboxField — themed checkbox with a label. Built on a real
 * `<input type="checkbox">` (visually hidden, still focusable) so Space to
 * toggle, Tab focus and form semantics keep working natively; the box and
 * tick are drawn with CSS so they follow the theme tokens instead of the
 * OS-native control.
 *
 * Uses v-model with a boolean. For on/off settings prefer ToggleSwitch.
 */

const model = defineModel<boolean>({ required: true });

defineProps<{
  /** Label shown next to the box. */
  label?: string;
  /** Disables interaction and greys out the visual. */
  disabled?: boolean;
  /** Optional id for <label for=…> association. */
  id?: string;
}>();
</script>

<template>
  <label class="checkbox" :class="{ 'is-disabled': disabled }">
    <input :id="id" v-model="model" type="checkbox" :disabled="disabled" class="checkbox-input" />
    <span class="checkbox-box" aria-hidden="true">
      <svg viewBox="0 0 12 12" class="checkbox-tick">
        <path d="M2.5 6.3 5 8.8 9.5 3.6" />
      </svg>
    </span>
    <span v-if="label" class="checkbox-label">{{ label }}</span>
    <slot />
  </label>
</template>

<style scoped>
.checkbox {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
  user-select: none;
  color: var(--color-text);
  font-size: 13px;
}

.checkbox.is-disabled {
  cursor: not-allowed;
  opacity: 0.5;
}

.checkbox-input {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.checkbox-box {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  flex-shrink: 0;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: 4px;
  transition:
    background 0.15s ease,
    border-color 0.15s ease;
}

.checkbox:hover:not(.is-disabled) .checkbox-box {
  border-color: var(--color-primary);
}

.checkbox-tick {
  width: 12px;
  height: 12px;
  fill: none;
  stroke: var(--color-bg);
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
  stroke-dasharray: 14;
  stroke-dashoffset: 14;
  opacity: 0;
  transition:
    stroke-dashoffset 0.18s ease,
    opacity 0.1s ease;
}

.checkbox-input:checked + .checkbox-box {
  background: var(--color-primary);
  border-color: var(--color-primary);
}

.checkbox-input:checked + .checkbox-box .checkbox-tick {
  stroke-dashoffset: 0;
  opacity: 1;
}

.checkbox-input:focus-visible + .checkbox-box {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {
  .checkbox-box,
  .checkbox-tick {
    transition: none;
  }
}
</style>
