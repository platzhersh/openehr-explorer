<script setup lang="ts">
import { ref, watch } from "vue";
import { useServerStore } from "../stores/server";
import { useEhrStore } from "../stores/ehr";
import { useAnalytics } from "../composables/useAnalytics";
import CheckboxField from "./CheckboxField.vue";
import { useFocusTrap } from "../composables/useFocusTrap";
import { validateSubject } from "../lib/ehrStatus";

const props = defineProps<{
  open: boolean;
  ehrId: string;
  isQueryable: boolean | null;
  isModifiable: boolean | null;
  subjectNamespace: string | null;
  subjectId: string | null;
}>();

const emit = defineEmits<{
  close: [];
  saved: [];
}>();

const serverStore = useServerStore();
const ehrStore = useEhrStore();
const analytics = useAnalytics();

const isQueryable = ref(true);
const isModifiable = ref(true);
const subjectNamespace = ref("");
const subjectId = ref("");
const saving = ref(false);
const error = ref<string | null>(null);

// Start from what the EHR currently has each time the dialog opens.
watch(
  () => props.open,
  (open) => {
    if (!open) return;
    isQueryable.value = props.isQueryable ?? true;
    isModifiable.value = props.isModifiable ?? true;
    subjectNamespace.value = props.subjectNamespace ?? "";
    subjectId.value = props.subjectId ?? "";
    error.value = null;
  },
  { immediate: true },
);

async function handleSubmit() {
  if (!serverStore.activeServerId) {
    error.value = "No active server selected";
    return;
  }
  const subject = validateSubject(subjectNamespace.value, subjectId.value);
  if (!subject.ok) {
    error.value = subject.message;
    return;
  }

  saving.value = true;
  error.value = null;
  try {
    await ehrStore.updateEhrStatus(serverStore.activeServerId, props.ehrId, {
      is_queryable: isQueryable.value,
      is_modifiable: isModifiable.value,
      subject_namespace: subject.namespace,
      subject_id: subject.id,
    });
    void analytics.track("ehr_status_updated", { outcome: "success" });
    emit("saved");
  } catch (e) {
    error.value = String(e);
    void analytics.track("ehr_status_updated", { outcome: "error" });
  } finally {
    saving.value = false;
  }
}

function handleClose() {
  if (saving.value) return;
  emit("close");
}

const dialogOverlayEl = ref<HTMLElement | null>(null);
useFocusTrap(dialogOverlayEl);
</script>

<template>
  <div
    v-if="open"
    ref="dialogOverlayEl"
    class="dialog-overlay"
    @click.self="handleClose"
    @keydown.esc.prevent="handleClose"
  >
    <dialog open class="dialog" aria-modal="true" aria-labelledby="ehr-status-edit-title">
      <div class="dialog-header">
        <h2 id="ehr-status-edit-title">Edit EHR status</h2>
        <button type="button" class="close-btn" aria-label="Close" @click="handleClose">×</button>
      </div>

      <div class="dialog-body">
        <form @submit.prevent="handleSubmit">
          <div class="form-section">
            <h3>Flags</h3>
            <div class="form-row">
              <CheckboxField v-model="isQueryable" label="Is Queryable" />
              <CheckboxField v-model="isModifiable" label="Is Modifiable" />
            </div>
          </div>

          <div class="form-section">
            <h3>Subject identity</h3>
            <div class="form-row">
              <div class="form-field">
                <label for="ehr-status-namespace">Namespace</label>
                <input
                  id="ehr-status-namespace"
                  v-model="subjectNamespace"
                  type="text"
                  class="input"
                  placeholder="e.g., uk.nhs.nhs_number, ch.ahv"
                />
              </div>
              <div class="form-field">
                <label for="ehr-status-subject-id">External ID</label>
                <input
                  id="ehr-status-subject-id"
                  v-model="subjectId"
                  type="text"
                  class="input"
                  placeholder="The identifier value"
                />
              </div>
            </div>
            <span class="field-hint">
              Leave both empty to keep the current subject. Saving creates a new EHR_STATUS version.
            </span>
          </div>

          <div v-if="error" class="error-banner" role="alert">{{ error }}</div>

          <div class="dialog-actions">
            <button type="button" class="btn btn-secondary" :disabled="saving" @click="handleClose">
              Cancel
            </button>
            <button type="submit" class="btn btn-primary" :disabled="saving">
              {{ saving ? "Saving..." : "Save" }}
            </button>
          </div>
        </form>
      </div>
    </dialog>
  </div>
</template>

<style scoped>
.dialog-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.6);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.dialog {
  background: var(--color-bg);
  border-radius: var(--radius);
  width: 90%;
  max-width: 560px;
  max-height: 90vh;
  overflow: auto;
  box-shadow: 0 10px 40px rgba(0, 0, 0, 0.4);
}

.dialog-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 20px 24px;
  border-bottom: 1px solid var(--color-border);
}

.dialog-header h2 {
  font-size: 18px;
  font-weight: 600;
  margin: 0;
}

.close-btn {
  background: none;
  border: none;
  font-size: 28px;
  color: var(--color-text-muted);
  cursor: pointer;
  padding: 0;
  width: 32px;
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
}
.close-btn:hover {
  background: var(--color-surface);
}

.dialog-body {
  padding: 24px;
}

.form-section {
  margin-bottom: 24px;
}

.form-section h3 {
  font-size: 14px;
  font-weight: 600;
  margin: 0 0 12px 0;
  color: var(--color-text-secondary);
}

.form-row {
  display: flex;
  gap: 16px;
}

.form-field {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.form-field label {
  font-size: 13px;
  font-weight: 500;
  color: var(--color-text-secondary);
}

.field-hint {
  display: block;
  margin-top: 8px;
  font-size: 11px;
  color: var(--color-text-muted);
}

.error-banner {
  padding: 12px;
  background: rgba(255, 90, 90, 0.1);
  border: 1px solid rgba(255, 90, 90, 0.3);
  border-radius: var(--radius);
  color: var(--color-error);
  font-size: 13px;
  margin-bottom: 16px;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 12px;
  margin-top: 24px;
}
</style>
