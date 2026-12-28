<script setup lang="ts">
/** Confirmation before retiring a template (inactive, not deleted), or before reversing that. */
import { computed } from "vue";
import ConfirmDialog from "./ConfirmDialog.vue";

const props = defineProps<{
  /** "retire" makes the template inactive; "unretire" reverses it. */
  action: "retire" | "unretire";
  templateId: string;
  serverName: string | null;
  /** Shown inside the dialog when the server refused the request. */
  error?: string | null;
  busy?: boolean;
}>();

const emit = defineEmits<{
  confirm: [];
  cancel: [];
}>();

const unretire = computed(() => props.action === "unretire");
</script>

<template>
  <ConfirmDialog
    :title="unretire ? 'Unretire template?' : 'Retire template?'"
    :confirm-label="
      unretire
        ? busy
          ? 'Unretiring…'
          : 'Unretire template'
        : busy
          ? 'Retiring…'
          : 'Retire template'
    "
    id-prefix="retire-template"
    @confirm="!busy && emit('confirm')"
    @cancel="emit('cancel')"
  >
    <p>
      The template <strong class="mono">{{ templateId }}</strong>
      <template v-if="serverName"> on <strong>{{ serverName }}</strong></template> will be
      <template v-if="unretire"><strong>unretired</strong>: it becomes active again.</template>
      <template v-else
        ><strong>retired</strong>: it stays on the server but is no longer active.</template
      >
    </p>
    <p class="hint">
      <template v-if="unretire">Only works on a template that is currently retired.</template>
      <template v-else>
        Unlike deleting, retiring keeps every version, and it can be reversed with Unretire.
      </template>
      Needs the server's Admin API and admin rights.
    </p>
    <p v-if="error" class="warning" role="alert">{{ error }}</p>
  </ConfirmDialog>
</template>

<style scoped>
p {
  margin: 0 0 12px;
}
.mono {
  font-family: var(--font-mono, monospace);
  word-break: break-all;
}
.warning {
  color: var(--color-error);
}
.hint {
  color: var(--color-text-secondary);
}
</style>
