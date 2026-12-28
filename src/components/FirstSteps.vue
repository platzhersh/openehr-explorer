<!--
  Path to the first composition, shown where a server has no data yet
  (ADR-0044). Only the first open step gets the filled button.
-->
<script setup lang="ts">
import { computed } from "vue";
import CheckIcon from "./CheckIcon.vue";

const props = defineProps<{
  serverName: string;
  ehrCount: number;
  templateCount: number;
}>();

const emit = defineEmits<{
  createEhr: [];
  uploadTemplate: [];
  newComposition: [];
}>();

const steps = computed(() => {
  const hasEhr = props.ehrCount > 0;
  const hasTemplate = props.templateCount > 0;
  const list = [
    { title: "Connect a server", note: props.serverName, done: true },
    {
      title: "Create an EHR",
      note: "One per patient",
      done: hasEhr,
      action: "Create EHR",
      run: () => emit("createEhr"),
    },
    {
      title: "Upload a template",
      note: "Defines what a composition contains",
      done: hasTemplate,
      action: "Upload template",
      run: () => emit("uploadTemplate"),
    },
    {
      title: "Add a composition",
      note: "Needs an EHR and a template",
      done: false,
      action: hasEhr && hasTemplate ? "New composition" : undefined,
      run: () => emit("newComposition"),
    },
  ];
  const current = list.findIndex((s) => !s.done);
  return list.map((s, i) => ({ ...s, current: i === current }));
});
</script>

<template>
  <section class="first-steps" aria-labelledby="first-steps-title">
    <h3 id="first-steps-title">Get to your first composition</h3>
    <ol>
      <li
        v-for="(step, i) in steps"
        :key="step.title"
        :class="{ done: step.done, current: step.current }"
        :aria-current="step.current ? 'step' : undefined"
      >
        <span class="mark" aria-hidden="true">
          <CheckIcon v-if="step.done" />
          <template v-else>{{ i + 1 }}</template>
        </span>
        <span class="text">
          <strong>{{ step.title }}</strong>
          <span v-if="step.done" class="visually-hidden">(done)</span>
          <span class="note">{{ step.note }}</span>
        </span>
        <button
          v-if="step.action && !step.done"
          type="button"
          class="btn"
          :class="{ 'btn-primary': step.current }"
          @click="step.run?.()"
        >
          {{ step.action }}
        </button>
      </li>
    </ol>
  </section>
</template>

<style scoped>
.first-steps {
  width: 100%;
  max-width: 520px;
  text-align: left;
}
h3 {
  font-size: 16px;
  margin-bottom: 8px;
}
ol {
  list-style: none;
}
li {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 0;
}
.mark {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  border: 1px solid var(--color-border);
  border-radius: 50%;
  color: var(--color-text-muted);
  font-size: 12px;
}
.done .mark,
.current .mark {
  border-color: var(--color-primary);
  color: var(--color-primary);
}
.text {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
}
.note {
  color: var(--color-text-muted);
  font-size: 12px;
  overflow-wrap: anywhere;
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
</style>
