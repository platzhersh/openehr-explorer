<script setup lang="ts">
import { computed } from "vue";
import { readableTimestamp } from "../lib/timestamps";

const props = defineProps<{
  /** ISO 8601 date or date-time. Anything else is shown unchanged. */
  value: string;
  seconds?: boolean;
}>();

const readable = computed(() => readableTimestamp(props.value, { seconds: props.seconds }));
</script>

<template>
  <!-- Focusable so the full value is reachable from the keyboard too. -->
  <time v-if="readable" tabindex="0" :datetime="value" :data-tooltip="value">{{ readable }}</time>
  <span v-else>{{ value }}</span>
</template>
