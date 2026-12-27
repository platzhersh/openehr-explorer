<script setup lang="ts">
// Terminology server combobox (OEH-152). A text field whose value *is* the
// server URL, with a dropdown of servers from the HL7 registry that filters
// as you type (name, URL, registry, country). Anything typed is kept as-is, so
// custom URLs always work and saving is never blocked — if the registry list
// is empty (offline + no bundled data) this is just a text input.
import { computed, nextTick, onUnmounted, ref, useId, watch } from "vue";
import PlugIcon from "./PlugIcon.vue";
import { invoke } from "@tauri-apps/api/core";
import { useTxServers } from "../composables/useTxServers";
import { useAnalytics } from "../composables/useAnalytics";
import { filterTxServers, sameUrl, type TxServer } from "../lib/txServers";

const props = defineProps<{
  /** Visible label text (rendered here so `for`/`id` stay paired). */
  label: string;
  placeholder?: string;
  /** URL the "Test" button checks when the field is empty (e.g. inherited default). */
  fallbackUrl?: string;
}>();

const modelValue = defineModel<string | null>({ default: null });

const { servers, source, loading } = useTxServers();

const inputId = useId();
const listboxId = useId();
const rootRef = ref<HTMLElement | null>(null);
const listRef = ref<HTMLUListElement | null>(null);

const isOpen = ref(false);
const query = ref("");
const highlighted = ref(0);
const testing = ref(false);
const testResult = ref<{ ok: boolean; text: string } | null>(null);

type Row = { kind: "server"; server: TxServer } | { kind: "custom"; url: string };

const rows = computed<Row[]>(() => {
  const matches: Row[] = filterTxServers(servers.value, query.value).map((server) => ({
    kind: "server",
    server,
  }));
  const q = query.value.trim();
  if (!q || servers.value.some((s) => sameUrl(s.url, q))) return matches;
  const custom: Row = { kind: "custom", url: q };
  return /^https?:\/\//i.test(q) ? [custom, ...matches] : [...matches, custom];
});

const sourceNote = computed(() => {
  if (loading.value && servers.value.length === 0) return "Loading HL7 registry…";
  if (servers.value.length === 0) return "Registry unavailable — type a URL.";
  const labels = { bundled: "bundled snapshot (offline)", cache: "cached", network: "live" };
  const label = labels[source.value ?? "network"];
  return `${servers.value.length} servers · HL7 registry, ${label}`;
});

function open() {
  if (isOpen.value) return;
  isOpen.value = true;
  query.value = "";
  const idx = rows.value.findIndex(
    (r) => r.kind === "server" && sameUrl(r.server.url, modelValue.value ?? ""),
  );
  highlighted.value = Math.max(idx, 0);
}

function close() {
  isOpen.value = false;
}

function onInput(e: Event) {
  const v = (e.target as HTMLInputElement).value;
  modelValue.value = v;
  testResult.value = null;
  query.value = v;
  isOpen.value = true;
  highlighted.value = 0;
}

function choose(row: Row) {
  modelValue.value = row.kind === "server" ? row.server.url : row.url;
  testResult.value = null;
  close();
}

function scrollIntoView() {
  nextTick(() =>
    listRef.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" }),
  );
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === "ArrowDown") {
    e.preventDefault();
    if (!isOpen.value) return open();
    highlighted.value = Math.max(Math.min(highlighted.value + 1, rows.value.length - 1), 0);
    scrollIntoView();
  } else if (e.key === "ArrowUp" && isOpen.value) {
    e.preventDefault();
    highlighted.value = Math.max(highlighted.value - 1, 0);
    scrollIntoView();
  } else if (e.key === "Enter" && isOpen.value) {
    // Enter picks the highlighted row instead of submitting the surrounding form.
    e.preventDefault();
    const row = rows.value[highlighted.value];
    if (row) choose(row);
    else close();
  } else if (e.key === "Escape" && isOpen.value) {
    e.stopPropagation(); // don't also close an enclosing dialog
    close();
  }
}

function onDocumentMousedown(e: MouseEvent) {
  if (isOpen.value && !rootRef.value?.contains(e.target as Node)) close();
}
document.addEventListener("mousedown", onDocumentMousedown);
onUnmounted(() => document.removeEventListener("mousedown", onDocumentMousedown));

watch(rows, (r) => {
  highlighted.value = Math.min(Math.max(highlighted.value, 0), Math.max(r.length - 1, 0));
});

// Tab/shift-Tab out of the picker: close the popup, but not while focus
// moves between the input and the Test button inside it.
function onFocusOut(e: FocusEvent) {
  if (!rootRef.value?.contains(e.relatedTarget as Node | null)) close();
}

const targetUrl = computed(() => (modelValue.value?.trim() || props.fallbackUrl || "").trim());

const analytics = useAnalytics();

async function testServer() {
  const tested = targetUrl.value;
  testing.value = true;
  testResult.value = null;
  try {
    const text = await invoke<string>("test_tx_server", { url: tested });
    // Drop a stale result if the user switched URL while the test ran.
    void analytics.track("terminology_server_tested", { outcome: "success" });
    if (tested === targetUrl.value) testResult.value = { ok: true, text };
  } catch (e) {
    void analytics.track("terminology_server_tested", { outcome: "error" });
    if (tested === targetUrl.value) testResult.value = { ok: false, text: String(e) };
  } finally {
    testing.value = false;
  }
}
</script>

<template>
  <div ref="rootRef" class="tx-select" @focusout="onFocusOut">
    <label :for="inputId">{{ label }}</label>
    <div class="tx-select-row">
      <input
        :id="inputId"
        class="input tx-select-input"
        type="text"
        role="combobox"
        autocomplete="off"
        spellcheck="false"
        aria-autocomplete="list"
        :aria-expanded="isOpen"
        :aria-controls="listboxId"
        :aria-activedescendant="isOpen && rows.length ? `${listboxId}-${highlighted}` : undefined"
        :placeholder="placeholder"
        :value="modelValue ?? ''"
        @input="onInput"
        @focus="open"
        @click="open"
        @keydown="onKeydown"
      />
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        :disabled="!targetUrl || testing"
        @click="testServer"
      >
        <PlugIcon />
        {{ testing ? "Testing…" : "Test" }}
      </button>
    </div>

    <div v-if="isOpen" class="tx-select-panel">
      <ul :id="listboxId" ref="listRef" class="tx-select-list" role="listbox" :aria-label="label">
        <li
          v-for="(row, i) in rows"
          :id="`${listboxId}-${i}`"
          :key="row.kind === 'server' ? row.server.url : '__custom__'"
          role="option"
          class="tx-select-option"
          :class="{ 'is-highlighted': i === highlighted }"
          :aria-selected="i === highlighted"
          @mouseenter="highlighted = i"
          @mousedown.prevent="choose(row)"
        >
          <template v-if="row.kind === 'custom'">
            Use custom URL: <code>{{ row.url }}</code>
          </template>
          <template v-else>
            <span class="tx-option-main">
              <span class="tx-option-name">{{ row.server.name }}</span>
              <span class="tx-option-meta">
                <span class="tx-option-version">{{ row.server.fhir_version }}</span>
                <span v-if="row.server.requires_auth" class="badge badge-auth">Auth required</span>
              </span>
            </span>
            <span class="tx-option-sub">
              <code>{{ row.server.url }}</code> · {{ row.server.registry_name }}
            </span>
          </template>
        </li>
        <li v-if="rows.length === 0" class="tx-select-empty">No matching servers</li>
      </ul>
      <div class="tx-select-footer">{{ sourceNote }}</div>
    </div>

    <output v-if="testResult" class="tx-select-test" :class="testResult.ok ? 'is-ok' : 'is-error'">
      {{ testResult.text }}
    </output>
  </div>
</template>

<style scoped>
.tx-select {
  position: relative;
}
.tx-select > label {
  display: block;
  margin-bottom: 4px;
}
.tx-select-row {
  display: flex;
  gap: 8px;
  align-items: center;
}
.tx-select-input {
  flex: 1;
  min-width: 0;
}
.tx-select-panel {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  right: 0;
  z-index: 1000;
  background: var(--color-bg-secondary);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  overflow: hidden;
}
.tx-select-list {
  list-style: none;
  margin: 0;
  padding: 4px 0;
  max-height: 280px;
  overflow-y: auto;
}
.tx-select-option {
  padding: 6px 12px;
  font-size: 13px;
  color: var(--color-text);
  cursor: pointer;
}
.tx-select-option.is-highlighted {
  background: var(--color-surface-hover);
}
.tx-option-main {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.tx-option-name {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tx-option-meta {
  display: flex;
  gap: 4px;
  flex-shrink: 0;
}
.tx-option-version {
  font-size: 11px;
  color: var(--color-text-secondary);
}
.tx-option-sub {
  display: block;
  font-size: 12px;
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.badge-auth {
  color: var(--color-warning, var(--color-text));
  border: 1px solid currentColor;
  background: transparent;
}
.tx-select-empty {
  padding: 10px 12px;
  font-size: 12px;
  color: var(--color-text-muted);
  text-align: center;
}
.tx-select-footer {
  padding: 6px 12px;
  font-size: 11px;
  color: var(--color-text-muted);
  border-top: 1px solid var(--color-border);
}
.tx-select-test {
  display: block;
  margin: 6px 0 0;
  font-size: 12px;
}
.tx-select-test.is-ok {
  color: var(--color-success, var(--color-text));
}
.tx-select-test.is-error {
  color: var(--color-error, var(--color-text));
}
</style>
