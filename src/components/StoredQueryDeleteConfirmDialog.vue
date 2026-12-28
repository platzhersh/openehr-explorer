<script setup lang="ts">
/** Explicit confirmation before permanently deleting a stored query version from the server. */
import ConfirmDialog from "./ConfirmDialog.vue";

defineProps<{
  queryName: string;
  version: string;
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
    title="Delete stored query?"
    :confirm-label="busy ? 'Deleting…' : 'Delete stored query'"
    id-prefix="delete-stored-query"
    @confirm="!busy && emit('confirm')"
    @cancel="emit('cancel')"
  >
    <p>
      Version <strong class="mono">{{ version }}</strong> of
      <strong class="mono">{{ queryName }}</strong>
      <template v-if="serverName"> on <strong>{{ serverName }}</strong></template> will be
      <strong>permanently removed</strong>. Other versions stay.
    </p>
    <p class="warning">Copy the AQL first if you may need it again.</p>
    <p class="hint">Needs admin rights and the server's Admin API switched on.</p>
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
