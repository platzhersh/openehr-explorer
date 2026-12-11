<script setup lang="ts">
/**
 * One-time, skippable "How did you hear about openEHR Explorer?" question
 * (OEH-178). Only shown after the user has said yes to analytics, never inside
 * the consent dialog itself. Choices are a fixed list; the optional text box
 * exists only for "Somewhere else".
 */
import { ref } from "vue";
import ConfirmDialog from "./ConfirmDialog.vue";
import { HEARD_ABOUT_CHOICES, MAX_OTHER_LENGTH } from "../lib/attribution";

const emit = defineEmits<{
  submit: [answer: { channel: string; other: string }];
  skip: [];
}>();

const channel = ref<string | null>(null);
const other = ref("");

function send() {
  if (channel.value) emit("submit", { channel: channel.value, other: other.value });
  else emit("skip");
}
</script>

<template>
  <ConfirmDialog
    title="How did you hear about openEHR Explorer?"
    confirm-label="Send"
    cancel-label="Skip"
    variant="primary"
    id-prefix="heard-about"
    @confirm="send"
    @cancel="emit('skip')"
  >
    <fieldset class="choices">
      <legend class="hint">
        Optional, asked once. It is sent anonymously, like the other usage data you agreed to.
      </legend>
      <label v-for="c in HEARD_ABOUT_CHOICES" :key="c.id" class="choice">
        <input v-model="channel" type="radio" name="heard-about" :value="c.id" />
        {{ c.label }}
      </label>
    </fieldset>
    <label v-if="channel === 'other'" class="other">
      Where? (optional, please no personal data)
      <input
        v-model="other"
        class="input"
        type="text"
        :maxlength="MAX_OTHER_LENGTH"
        autocomplete="off"
      />
    </label>
  </ConfirmDialog>
</template>

<style scoped>
.choices {
  border: 0;
  display: grid;
  gap: 6px;
}
.hint {
  color: var(--color-text-secondary);
  font-size: 13px;
  margin-bottom: 6px;
}
.choice {
  display: flex;
  gap: 8px;
  align-items: center;
  cursor: pointer;
}
.other {
  display: grid;
  gap: 4px;
  margin-top: 10px;
  font-size: 13px;
  color: var(--color-text-secondary);
}
</style>
