<script setup lang="ts">
/** Explicit confirmation before retiring a template. */
import ConfirmDialog from "./ConfirmDialog.vue";

defineProps<{
  templateId: string;
  serverName: string | null;
  /** Shown inside the dialog when the server refused the deletion. */
  error?: string | null;
  busy?: boolean;
}>();

const emit = defineEmits<{
  confirm: [];
  cancel: [];
}>();
</script>

<template>
  <ConfirmDialog
    title="Retire template?"
    :confirm-label="busy ? 'Retiring…' : 'Retire template'"
    id-prefix="retire-template"
    @confirm="!busy && emit('confirm')"
    @cancel="emit('cancel')"
  >
    <p>
      The template <strong class="mono">{{ templateId }}</strong>
      <template v-if="serverName"> on <strong>{{ serverName }}</strong></template> will be
      <strong>retired</strong>: it stays on the server but is no longer active.
    </p>
    <p class="hint">
      Unlike deleting, retiring keeps every version and the server can restore it. Needs the
      server's Admin API and admin rights.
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
