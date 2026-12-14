<script setup lang="ts">
/**
 * One-time question: does the user want product tours at all? Asked before the
 * first tour would auto-start, so experienced users answer once instead of
 * dismissing a tour on every screen. Says where to change the answer later.
 */
import ConfirmDialog from "./ConfirmDialog.vue";

defineProps<{
  /** Shown when saving the answer failed; the dialog stays open for a retry. */
  error?: string | null;
}>();

const emit = defineEmits<{
  accept: [];
  decline: [];
}>();
</script>

<template>
  <ConfirmDialog
    title="Show product tours?"
    confirm-label="Yes, show tours"
    cancel-label="No thanks"
    variant="primary"
    id-prefix="tours-preference"
    @confirm="emit('accept')"
    @cancel="emit('decline')"
  >
    <p>
      Short guided tours can introduce the app and each screen the first time you visit it, plus a
      summary after updates.
    </p>
    <p class="hint">
      You can change this any time under <strong>Settings → Product Tours</strong>, where you can
      also replay tours on demand.
    </p>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
  </ConfirmDialog>
</template>

<style scoped>
p {
  margin: 0 0 10px;
}
.error {
  color: var(--color-error);
  font-size: 13px;
  margin-top: 10px;
}
.hint {
  margin-bottom: 0;
  color: var(--color-text-secondary);
  font-size: 13px;
}
</style>
