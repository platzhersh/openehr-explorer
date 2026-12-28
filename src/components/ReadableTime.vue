<script setup lang="ts">
import { computed } from "vue";
import { readableTimestamp } from "../lib/timestamps";
import { showTooltipNow } from "../lib/tooltipControl";

const props = defineProps<{
  /** ISO 8601 date or date-time. Anything else is shown unchanged. */
  value: string;
  seconds?: boolean;
  /** Text only, for use inside another button, which can't hold a button. */
  plain?: boolean;
}>();

const readable = computed(() => readableTimestamp(props.value, { seconds: props.seconds }));
</script>

<template>
  <span v-if="!readable">{{ value }}</span>
  <time v-else-if="plain" :datetime="value" :data-tooltip="value">{{ readable }}</time>
  <!-- A button, so the full value is reachable from the keyboard too. -->
  <button
    v-else
    type="button"
    class="readable-time"
    :data-tooltip="value"
    @click="showTooltipNow($event.currentTarget as HTMLElement)"
  >
    <time :datetime="value">{{ readable }}</time>
  </button>
</template>

<style scoped>
/* Zero specificity, so a class from the parent can still style it. */
:where(.readable-time) {
  padding: 0;
  border: none;
  background: none;
  color: inherit;
  font: inherit;
  text-align: inherit;
  cursor: inherit;
}
</style>
