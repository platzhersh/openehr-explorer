<script setup lang="ts">
// Filters the template list by server-side tags (Better Platform). Applied on
// submit rather than while typing, as each filter is a server request.
import { ref } from "vue";
import { parseTagFilter } from "../lib/templateTags";

defineProps<{
  /** Whether a tag filter is currently narrowing the list. */
  active?: boolean;
  loading?: boolean;
  error?: string | null;
}>();

const emit = defineEmits<{ apply: [criteria: string[]]; clear: [] }>();

const input = ref("");

function submit() {
  const criteria = parseTagFilter(input.value);
  if (criteria.length) emit("apply", criteria);
  else emit("clear");
}

function clear() {
  input.value = "";
  emit("clear");
}
</script>

<template>
  <form class="tag-filter" @submit.prevent="submit">
    <div class="tag-filter-row">
      <input
        v-model="input"
        class="input tag-input"
        aria-label="Filter by template tags"
        placeholder="Tags, e.g. ward:icu|ward:er & wound"
        data-tooltip="& means and, | means or. Press Enter to apply."
      />
      <button type="submit" class="btn btn-sm" :disabled="loading">
        {{ loading ? "Filtering..." : "Filter" }}
      </button>
      <button v-if="active || error" type="button" class="btn btn-sm" @click="clear">Clear</button>
    </div>
    <p v-if="error" class="tag-error" role="alert">{{ error }}</p>
  </form>
</template>

<style scoped>
.tag-filter {
  padding: 0 8px 8px;
}

.tag-filter-row {
  display: flex;
  gap: 6px;
}

.tag-input {
  flex: 1;
  min-width: 0;
  font-size: 12px;
}

.tag-error {
  margin: 6px 0 0;
  font-size: 12px;
  color: var(--color-error);
  overflow-wrap: anywhere;
}
</style>
