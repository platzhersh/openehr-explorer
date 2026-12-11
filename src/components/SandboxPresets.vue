<script setup lang="ts">
// "Try a sandbox" list for people without a CDR of their own (OEH-175).
import { SANDBOX_PRESETS, type SandboxPreset } from "../lib/sandboxPresets";

defineProps<{
  /** Id of the preset being set up, to disable the buttons meanwhile. */
  busy?: string | null;
}>();

defineEmits<{
  select: [preset: SandboxPreset];
}>();
</script>

<template>
  <section class="sandbox-presets" aria-labelledby="sandbox-presets-title">
    <h4 id="sandbox-presets-title">Try a sandbox</h4>
    <ul>
      <li v-for="preset in SANDBOX_PRESETS" :key="preset.id">
        <div class="preset-text">
          <strong>{{ preset.name }}</strong>
          <span>{{ preset.description }}</span>
        </div>
        <button
          type="button"
          class="btn btn-sm"
          :class="{ 'btn-primary': preset.auth === 'none' }"
          :disabled="!!busy"
          :aria-label="`${preset.auth === 'none' ? 'Connect to' : 'Set up'} ${preset.name}`"
          @click="$emit('select', preset)"
        >
          {{ busy === preset.id ? "Connecting…" : preset.auth === "none" ? "Connect" : "Set up" }}
        </button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.sandbox-presets {
  max-width: 560px;
  margin: 20px auto 0;
  text-align: left;
}
.sandbox-presets h4 {
  margin: 0 0 8px;
}
.sandbox-presets ul {
  margin: 0;
  padding: 0;
  list-style: none;
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
}
.sandbox-presets li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
}
.sandbox-presets li + li {
  border-top: 1px solid var(--color-border);
}
.preset-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.preset-text span {
  font-size: 12px;
  color: var(--color-text-secondary);
}
</style>
