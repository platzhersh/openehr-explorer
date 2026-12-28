<script setup lang="ts">
// A template's tags, collapsed by default: servers add many of their own.
import { ref } from "vue";
import CollapsibleSection from "./CollapsibleSection.vue";

defineProps<{ tags: Record<string, string[]> }>();

const open = ref(false);
</script>

<template>
  <CollapsibleSection
    v-if="Object.keys(tags).length"
    v-model:open="open"
    title="Tags"
    :summary="String(Object.keys(tags).length)"
  >
    <dl class="tag-list">
      <template v-for="(values, name) in tags" :key="name">
        <dt>{{ name }}</dt>
        <dd>{{ values.join(", ") }}</dd>
      </template>
    </dl>
  </CollapsibleSection>
</template>

<style scoped>
.tag-list {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 4px 12px;
  margin: 0;
  font-family: var(--font-mono);
  font-size: 12px;
}

dt {
  color: var(--color-text-secondary);
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
}
</style>
