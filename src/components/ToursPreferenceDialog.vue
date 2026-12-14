<script setup lang="ts">
/**
 * One-time question: does the user want product tours at all? Asked before the
 * first tour would auto-start, so experienced users answer once instead of
 * dismissing a tour on every screen. Says where to change the answer later.
 *
 * If the answer can't be saved (e.g. the settings file isn't writable) the
 * dialog explains what the user can do, like the server form does, and offers
 * "Continue without saving" so the question can never lock them out of the app.
 */
import ConfirmDialog from "./ConfirmDialog.vue";
import CopyButton from "./CopyButton.vue";

defineProps<{
  /** Set after a failed save: the choice made and, for write failures, the app's data folder. */
  failure?: { enabled: boolean; dir: string | null } | null;
}>();

const emit = defineEmits<{
  accept: [];
  decline: [];
  retry: [];
  continue: [];
}>();
</script>

<template>
  <ConfirmDialog
    :title="failure ? 'Couldn\u2019t save your choice' : 'Show product tours?'"
    :confirm-label="failure ? 'Try again' : 'Yes, show tours'"
    :cancel-label="failure ? 'Continue without saving' : 'No thanks'"
    variant="primary"
    id-prefix="tours-preference"
    @confirm="failure ? emit('retry') : emit('accept')"
    @cancel="failure ? emit('continue') : emit('decline')"
  >
    <template v-if="failure">
      <p data-testid="tours-save-failure">
        The app can't write to its settings file. Check that antivirus or folder permissions aren't
        blocking it{{ failure.dir ? ", or create this folder yourself" : "" }}, then press Try
        again.
      </p>
      <p v-if="failure.dir" class="hint-path">
        <code>{{ failure.dir }}</code>
        <CopyButton :text="failure.dir" title="Copy folder path" />
      </p>
      <p class="hint">
        You can also continue without saving: your choice applies until you quit, and you'll be
        asked again next time.
      </p>
    </template>
    <template v-else>
      <p>
        Short guided tours can introduce the app and each screen the first time you visit it, plus a
        summary after updates.
      </p>
      <p class="hint">
        You can change this any time under <strong>Settings → Product Tours</strong>, where you can
        also replay tours on demand.
      </p>
    </template>
  </ConfirmDialog>
</template>

<style scoped>
p {
  margin: 0 0 10px;
}
.hint {
  color: var(--color-text-secondary);
  font-size: 13px;
  margin-bottom: 0;
}
.hint-path {
  display: flex;
  align-items: center;
  gap: 6px;
  word-break: break-all;
}
</style>
