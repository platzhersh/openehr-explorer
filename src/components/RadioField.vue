<script setup lang="ts">
/**
 * RadioField — themed radio option with a label, the round sibling of
 * CheckboxField. Built on a real `<input type="radio">` (visually hidden,
 * still focusable) so arrow-key navigation within a `name` group, Tab focus
 * and form semantics keep working natively; the ring and dot are drawn with
 * CSS so they follow the theme tokens.
 *
 * Use one per option with the same `name` and a shared v-model; `value` is
 * what the model is set to when this option is picked.
 */

const model = defineModel<string | null>({ required: true });

defineProps<{
  /** Value the model takes when this option is selected. */
  value: string;
  /** Shared by every option in the group (arrow-key navigation). */
  name?: string;
  /** Label shown next to the radio. */
  label?: string;
  /** Disables interaction and greys out the visual. */
  disabled?: boolean;
  /** Optional id for <label for=…> association. */
  id?: string;
}>();
</script>

<template>
  <label class="radio" :class="{ 'is-disabled': disabled }">
    <input
      :id="id"
      v-model="model"
      type="radio"
      :name="name"
      :value="value"
      :disabled="disabled"
      class="radio-input"
    />
    <span class="radio-circle" aria-hidden="true">
      <span class="radio-dot"></span>
    </span>
    <span v-if="label" class="radio-label">{{ label }}</span>
    <slot />
  </label>
</template>

<style scoped>
.radio {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
  user-select: none;
  color: var(--color-text);
  font-size: 13px;
}

.radio.is-disabled {
  cursor: not-allowed;
  opacity: 0.5;
}

.radio-input {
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

.radio-circle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  flex-shrink: 0;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: 50%;
  transition:
    background 0.15s ease,
    border-color 0.15s ease;
}

.radio:hover:not(.is-disabled) .radio-circle {
  border-color: var(--color-primary);
}

.radio-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--color-bg);
  transform: scale(0);
  transition: transform 0.15s ease;
}

.radio-input:checked + .radio-circle {
  background: var(--color-primary);
  border-color: var(--color-primary);
}

.radio-input:checked + .radio-circle .radio-dot {
  transform: scale(1);
}

.radio-input:focus-visible + .radio-circle {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {
  .radio-circle,
  .radio-dot {
    transition: none;
  }
}
</style>
