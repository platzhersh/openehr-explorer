<!--
  The one empty state (ADR-0044). What it shows depends on why the view is empty:
  - nothing created yet: title, one line on what you get, the create button
  - setup missing: title, what is missing, a button that leads to the fix
  - no search/filter match: title and a Clear button
  - nothing selected, or the server has nothing to report: `quiet`, one line, no button
  A failed load is an error, not an empty state.
-->
<script setup lang="ts">
defineProps<{
  title?: string;
  description?: string;
  /** One muted line without heading or button. */
  quiet?: boolean;
}>();
</script>

<template>
  <div class="empty" :class="{ quiet }">
    <h3 v-if="title && !quiet">{{ title }}</h3>
    <p v-if="quiet">{{ description ?? title }}<slot /></p>
    <template v-else>
      <p v-if="description || $slots.default">{{ description }}<slot /></p>
      <div v-if="$slots.actions" class="actions"><slot name="actions" /></div>
    </template>
    <slot name="extra" />
  </div>
</template>

<style scoped>
.empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 40px 20px;
  text-align: center;
  color: var(--color-text-secondary);
  font-size: 13px;
}
.quiet {
  padding: 24px 16px;
  color: var(--color-text-muted);
}
h3 {
  font-size: 16px;
  color: var(--color-text);
}
p {
  overflow-wrap: anywhere;
}
p :deep(a) {
  color: var(--color-primary);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 8px;
  margin-top: 8px;
}
/* Link-styled actions look like buttons, whatever the view does with links. */
.actions :deep(a.btn) {
  text-decoration: none;
  color: var(--color-text);
}
.actions :deep(a.btn-primary) {
  color: #fff;
}
.actions :deep(a.btn-primary:hover) {
  color: var(--color-bg);
}
</style>
