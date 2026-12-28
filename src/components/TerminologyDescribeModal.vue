<script setup lang="ts">
/**
 * TerminologyDescribeModal — lightweight `CodeSystem/$lookup` popup.
 *
 * Opened from a template's "Bound Concepts" panel so a user can check what a
 * bound code means without leaving the template view (user tests showed that
 * jumping to the Terminology tab left people unsure how to get back). The
 * full Terminology Browser stays one click away via "Open in Terminology
 * Browser" for anyone who wants the other operations.
 */
import { computed, ref, watch } from "vue";
import CopyButton from "./CopyButton.vue";
import TerminologyPropertiesTable from "./TerminologyPropertiesTable.vue";
import { useModalDialog } from "../composables/useModalDialog";
import { useAnalytics } from "../composables/useAnalytics";
import {
  describeCode,
  isInternalOpenehrTerminology,
  terminologySystemAnalyticsKey,
  type CodeDescription,
} from "../lib/terminology";

const props = defineProps<{
  open: boolean;
  serverId: string | null;
  system: string;
  code: string;
  /** Template the modal was opened from — carried to the full browser's "Back to template" link. */
  fromTemplate?: string | null;
}>();

const emit = defineEmits<{
  close: [];
  /** The user chose to continue in the full Terminology Browser. */
  openInBrowser: [];
}>();

const analytics = useAnalytics();

// The code on screen: starts as `props.code`, then follows parent/child links.
// `history` holds the codes visited before it, for the Back button.
const currentCode = ref(props.code);
const history = ref<string[]>([]);

// openEHR's own terminologies have nothing to look up on a FHIR server, so the
// modal explains that instead of calling one and showing a "not found" error.
const isInternal = computed(() => isInternalOpenehrTerminology(props.system));

const loading = ref(false);
const error = ref<string | null>(null);
const result = ref<CodeDescription | null>(null);
// Guards against a slow response for a previous code overwriting the current one.
let requestId = 0;

async function load() {
  const id = ++requestId;
  result.value = null;
  error.value = null;
  if (isInternal.value) {
    loading.value = false;
    return;
  }
  if (!props.serverId) {
    error.value = "No server selected.";
    return;
  }
  loading.value = true;
  const system = props.system;
  try {
    const description = await describeCode(props.serverId, system, currentCode.value);
    if (id !== requestId) return;
    result.value = description;
    void analytics.track("terminology_query_run", {
      operation: "lookup",
      source: "template_modal",
      outcome: "success",
      system: terminologySystemAnalyticsKey(system),
    });
  } catch (e) {
    if (id !== requestId) return;
    error.value = String(e);
    void analytics.track("terminology_query_run", {
      operation: "lookup",
      source: "template_modal",
      outcome: "error",
      system: terminologySystemAnalyticsKey(system),
    });
  } finally {
    if (id === requestId) loading.value = false;
  }
}

// A new bound concept (or reopening) starts a fresh trail.
watch(
  () => [props.open, props.system, props.code] as const,
  () => {
    currentCode.value = props.code;
    history.value = [];
  },
);

watch(
  () => [props.open, props.system, currentCode.value] as const,
  ([isOpen]) => {
    if (isOpen) void load();
    else requestId++; // drop any in-flight response once closed
  },
  { immediate: true },
);

function followProperty(code: string) {
  if (code === currentCode.value) return;
  history.value.push(currentCode.value);
  currentCode.value = code;
}

function goBack() {
  const previous = history.value.pop();
  if (previous !== undefined) currentCode.value = previous;
}

const browserQuery = computed(() => ({
  system: props.system,
  code: currentCode.value,
  ...(props.fromTemplate ? { fromTemplate: props.fromTemplate } : {}),
}));

function handleClose() {
  emit("close");
}

// Native modal <dialog>: inert background, Tab trapping and focus restore.
const dialogRef = ref<HTMLDialogElement | null>(null);
useModalDialog(dialogRef);
</script>

<template>
  <!-- Escape fires the native `cancel`; a click on the backdrop targets the dialog itself. -->
  <dialog
    v-if="open"
    ref="dialogRef"
    class="dialog"
    aria-labelledby="terminology-modal-title"
    @cancel.prevent="handleClose"
    @keydown.esc.prevent="handleClose"
    @click.self="handleClose"
  >
    <div class="dialog-header">
      <h2 id="terminology-modal-title">Describe code</h2>
      <button
        type="button"
        class="close-btn"
        aria-label="Close dialog"
        data-tooltip="Close"
        @click="handleClose"
      >
        &times;
      </button>
    </div>

    <div class="dialog-body">
      <div class="result-meta">
        <button
          v-if="history.length"
          type="button"
          class="btn btn-ghost btn-sm"
          data-tooltip="Back to the previous code"
          @click="goBack"
        >
          ← Back
        </button>
        <span class="term-system">{{ system }}</span>
        <span class="term-code">{{ currentCode }}</span>
      </div>

      <p v-if="isInternal" class="status">
        <code>{{ system }}</code> is an internal openEHR terminology. Its codes are defined by the
        openEHR specification, not by a FHIR terminology server, so there is nothing to look up.
      </p>
      <p v-else-if="loading" class="status">Looking up…</p>
      <div v-else-if="error" class="error-msg">{{ error }}</div>

      <div v-else-if="result" class="result">
        <div class="result-header">
          <span class="result-display">{{ result.display || "(no display term)" }}</span>
          <CopyButton :text="result.code" title="Copy code" />
        </div>

        <div v-if="result.designations.length" class="result-section">
          <h4>Designations</h4>
          <ul class="designation-list">
            <li v-for="(d, i) in result.designations" :key="i">{{ d }}</li>
          </ul>
        </div>

        <div v-if="result.properties.length" class="result-section">
          <h4>Properties</h4>
          <TerminologyPropertiesTable :properties="result.properties" @lookup="followProperty" />
        </div>
      </div>
    </div>

    <div class="dialog-actions">
      <router-link
        v-if="!isInternal"
        class="btn btn-ghost btn-sm"
        :to="{ name: 'terminology', query: browserQuery }"
        data-tooltip="Open in the full Terminology Browser"
        @click="emit('openInBrowser')"
      >
        Open in Terminology Browser →
      </router-link>
      <button type="button" class="btn btn-secondary" autofocus @click="handleClose">Close</button>
    </div>
  </dialog>
</template>

<style scoped>
.dialog::backdrop {
  background: rgba(0, 0, 0, 0.6);
}

.dialog {
  /* The global reset zeroes margins; auto margins centre a modal <dialog>. */
  margin: auto;
  padding: 0;
  color: inherit;
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  width: 90%;
  max-width: 480px;
  max-height: 80vh;
  flex-direction: column;
  box-shadow: 0 10px 40px rgba(0, 0, 0, 0.4);
}
.dialog[open] {
  display: flex;
}

.dialog-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 20px;
  border-bottom: 1px solid var(--color-border);
}
.dialog-header h2 {
  font-size: 16px;
  font-weight: 600;
  margin: 0;
}

.close-btn {
  background: none;
  border: none;
  font-size: 26px;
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
  padding: 16px 20px;
  overflow-y: auto;
}

.result-meta {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 12px;
  font-size: 12px;
}
.term-code {
  font-family: var(--font-mono);
  color: var(--color-primary);
  font-weight: 500;
}

.status {
  color: var(--color-text-secondary);
  font-size: 13px;
  margin: 0;
}

.result-header {
  display: flex;
  align-items: center;
  gap: 10px;
}
.result-display {
  font-size: 15px;
  font-weight: 600;
  color: var(--color-text);
}

.result-section {
  margin-top: 14px;
}
.result-section h4 {
  font-size: 12px;
  font-weight: 600;
  color: var(--color-text-secondary);
  margin: 0 0 6px;
}

.term-system {
  font-size: 12px;
  color: var(--color-text-secondary);
}
.designation-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 13px;
}
.dialog-actions a.btn {
  text-decoration: none;
}
/* Keep Close on the right when the Terminology Browser link is hidden. */
.dialog-actions .btn-secondary {
  margin-left: auto;
}
.dialog-actions {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  padding: 12px 20px;
  border-top: 1px solid var(--color-border);
}
</style>
