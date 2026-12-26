<script setup lang="ts">
/**
 * Property/value table for a `CodeSystem/$lookup` result. Values that are codes
 * (parent, child, ...) get a button that asks the parent to look them up, so
 * users can walk the hierarchy.
 */
import { isLookupableProperty, type TerminologyProperty } from "../lib/terminology";

defineProps<{ properties: TerminologyProperty[] }>();
defineEmits<{ lookup: [code: string] }>();
</script>

<template>
  <table class="result-table">
    <thead>
      <tr>
        <th>Property</th>
        <th>Value</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="(p, i) in properties" :key="i">
        <td class="prop-code">{{ p.code }}</td>
        <td>
          <span class="value-cell">
            {{ p.value }}
            <button
              v-if="isLookupableProperty(p)"
              type="button"
              class="lookup-btn"
              :data-tooltip="`Look up ${p.value}`"
              :aria-label="`Look up ${p.code} ${p.value}`"
              @click="$emit('lookup', p.value.trim())"
            >
              <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true">
                <circle
                  cx="7"
                  cy="7"
                  r="4.5"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                />
                <path d="M10.5 10.5 14 14" stroke="currentColor" stroke-width="1.5" fill="none" />
              </svg>
            </button>
          </span>
        </td>
      </tr>
    </tbody>
  </table>
</template>

<style scoped>
.result-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
}
.result-table td,
.result-table th {
  padding: 6px 8px;
  border-bottom: 1px solid var(--color-border);
  text-align: left;
}
.result-table th {
  color: var(--color-text-secondary);
  font-weight: 600;
}
.prop-code {
  font-family: var(--font-mono);
  color: var(--color-text-secondary);
  white-space: nowrap;
}
.value-cell {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}
.lookup-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  padding: 0;
  color: var(--color-text-secondary);
  background: none;
  border: 1px solid var(--color-border);
  border-radius: 4px;
  cursor: pointer;
}
.lookup-btn:hover,
.lookup-btn:focus-visible {
  color: var(--color-primary);
  border-color: var(--color-primary);
}
</style>
