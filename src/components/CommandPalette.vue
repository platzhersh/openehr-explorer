<script setup lang="ts">
/**
 * Command palette (Ctrl/Cmd+K): type to filter quick actions, ↑/↓ to move,
 * Enter to run. Commands that need a value (e.g. "Search EHRs") switch the
 * input into a prompt for it, and "Run saved query" / "Switch server" into a
 * filterable list of choices; Enter then navigates with that value, Backspace
 * on an empty prompt goes back to the list, Escape closes.
 */
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  filterChoices,
  filterCommands,
  type PaletteAction,
  type PaletteChoice,
  type PaletteCommand,
} from "../lib/commandPalette";
import { isMacPlatform } from "../lib/navShortcuts";
import { useServerStore } from "../stores/server";
import { useQueryStore } from "../stores/query";
import { useInspectorStore } from "../stores/inspector";
import { useWhatsNewStore } from "../stores/whatsNew";
import { useAnalytics } from "../composables/useAnalytics";

const emit = defineEmits<{ close: [] }>();

const router = useRouter();
const serverStore = useServerStore();
const queryStore = useQueryStore();
const inspectorStore = useInspectorStore();
const whatsNewStore = useWhatsNewStore();
const analytics = useAnalytics();

const input = ref<HTMLInputElement | null>(null);
const text = ref("");
const active = ref(0);
// Set while a command is asking for a value or a pick from its list.
const pending = ref<PaletteCommand | null>(null);
// Saved queries are scoped to the active server, and the store may still hold
// another server's list, so they are only offered once the current load is done.
const queriesState = ref<"loading" | "ready" | "error">("loading");
const list = ref<HTMLUListElement | null>(null);

/** What the list renders, whichever step we are on. */
interface Row {
  key: string;
  label: string;
  detail?: string;
  hint?: string;
  shortcut?: string;
  current?: boolean;
}

const choices = computed<PaletteChoice[]>(() => {
  if (pending.value?.id === "query:run") {
    if (queriesState.value !== "ready") return [];
    return queryStore.savedQueries.map((q) => ({
      id: q.id,
      label: q.name,
      detail: q.query.replace(/\s+/g, " ").slice(0, 70),
    }));
  }
  if (pending.value?.id === "server:switch") {
    return serverStore.profiles.map((p) => ({
      id: p.id,
      label: p.name,
      detail: p.id === serverStore.activeServerId ? `${p.base_url} · active` : p.base_url,
    }));
  }
  return [];
});

const matchedChoices = computed(() => filterChoices(text.value, choices.value));
const matchedCommands = computed(() => filterCommands(text.value));

const rows = computed<Row[]>(() => {
  if (pending.value?.pick) {
    return matchedChoices.value.map((c) => ({
      key: c.id,
      label: c.label,
      detail: c.detail,
      current: pending.value?.id === "server:switch" && c.id === serverStore.activeServerId,
    }));
  }
  if (pending.value) return [];
  return matchedCommands.value.map((c) => ({
    key: c.id,
    label: c.label,
    hint: c.prompt || c.pick ? "…" : undefined,
    shortcut: c.shortcutKey ? shortcutLabel(c.shortcutKey, c.shortcutShift) : undefined,
  }));
});

const showList = computed(() => !pending.value || !!pending.value.pick);
const emptyText = computed(() => {
  const pick = pending.value?.pick;
  if (!pick) return "No matching commands";
  if (pending.value?.id === "query:run" && queriesState.value !== "ready") {
    return queriesState.value === "loading"
      ? "Loading saved queries…"
      : "Couldn't load saved queries";
  }
  return choices.value.length === 0 ? pick.empty : "No matching entries";
});
const stepLabel = computed(() => pending.value?.prompt?.label ?? pending.value?.pick?.label);
const stepPlaceholder = computed(
  () => pending.value?.prompt?.placeholder ?? pending.value?.pick?.placeholder,
);

const isMac = isMacPlatform();
function shortcutLabel(key: string, shift?: boolean): string {
  if (isMac) return `⌘${shift ? "⇧" : ""}${key}`;
  return `Ctrl+${shift ? "Shift+" : ""}${key}`;
}
const listId = "command-palette-list";

watch(text, () => (active.value = 0));

onMounted(() => input.value?.focus());

// The fixed command id only — never the typed value or the picked query/server.
function trackRun(command: PaletteCommand) {
  void analytics.track("command_palette_command_run", { command: command.id });
}

const DOCS_URL = "https://openehr-explorer.dev/docs.html";

async function perform(action: PaletteAction) {
  switch (action) {
    case "open-docs":
      await openUrl(DOCS_URL);
      void analytics.track("documentation_opened");
      break;
    case "show-whats-new":
      whatsNewStore.showLatest();
      void analytics.track("whats_new_shown", {
        version: whatsNewStore.entries[0]?.version ?? "unknown",
        source: "palette",
      });
      break;
    case "toggle-inspector":
      inspectorStore.cycleDrawer();
      break;
    case "clear-inspector":
      // The inspector asks for confirmation, like its own Clear button.
      inspectorStore.requestClear();
      break;
  }
}

async function run(command: PaletteCommand, value = "") {
  emit("close");
  trackRun(command);
  if (command.action) await perform(command.action);
  if (command.to) await router.push(command.to(value));
}

async function runChoice(command: PaletteCommand, choice: PaletteChoice) {
  emit("close");
  trackRun(command);
  if (command.id === "server:switch") {
    if (choice.id === serverStore.activeServerId) return;
    serverStore.setActiveServer(choice.id);
    // Server type only — never the profile name or URL.
    const serverType = serverStore.profiles.find((p) => p.id === choice.id)?.server_type;
    if (serverType) void analytics.track("server_switched", { server_type: serverType });
    return;
  }
  const saved = queryStore.savedQueries.find((q) => q.id === choice.id);
  if (!saved) return;
  queryStore.queryText = saved.query;
  if (command.to) await router.push(command.to(""));
}

async function choose(command: PaletteCommand) {
  if (!command.prompt && !command.pick) {
    void run(command);
    return;
  }
  pending.value = command;
  text.value = "";
  if (command.id === "query:run") {
    // Saved queries are a local file read, scoped to the active server.
    queriesState.value = "loading";
    try {
      await queryStore.loadSavedQueries(serverStore.activeServerId ?? undefined);
      queriesState.value = "ready";
    } catch (e) {
      console.error("Failed to load saved queries:", e);
      queriesState.value = "error";
    }
  }
  void nextTick(() => input.value?.focus());
}

function submit() {
  const command = pending.value;
  if (command?.pick) {
    const choice = matchedChoices.value[active.value];
    if (choice) void runChoice(command, choice);
    return;
  }
  if (command) {
    const value = text.value.trim();
    if (!value && !command.prompt?.optional) return;
    void run(command, value);
    return;
  }
  const picked = matchedCommands.value[active.value];
  if (picked) void choose(picked);
}

function chooseRow(index: number) {
  active.value = index;
  submit();
}

function move(delta: number) {
  const n = rows.value.length;
  if (!n) return;
  active.value = (active.value + delta + n) % n;
  // Keep the highlighted row visible in the scrollable list (incl. wrap-around).
  void nextTick(() =>
    list.value?.querySelector(".palette-item.active")?.scrollIntoView({ block: "nearest" }),
  );
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    emit("close");
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    move(1);
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    move(-1);
  } else if (e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    submit();
  } else if (e.key === "Backspace" && pending.value && !text.value) {
    pending.value = null;
  } else if (e.key === "Tab") {
    // Keep focus in the palette; the input is its only tab stop.
    e.preventDefault();
  }
}
</script>

<template>
  <Teleport to="body">
    <div class="palette-overlay" @mousedown.self="emit('close')">
      <dialog class="palette" open aria-label="Command palette">
        <div class="palette-input-row">
          <span v-if="pending" class="palette-chip">{{ stepLabel }}</span>
          <input
            ref="input"
            v-model="text"
            class="palette-input"
            type="text"
            autocomplete="off"
            spellcheck="false"
            :aria-controls="showList ? listId : undefined"
            :aria-label="pending ? stepLabel : 'Search commands'"
            :placeholder="pending ? stepPlaceholder : 'Type a command or page…'"
            @keydown="onKeydown"
          />
        </div>

        <ul v-if="showList" :id="listId" ref="list" class="palette-list">
          <li v-for="(row, i) in rows" :key="row.key">
            <button
              type="button"
              class="palette-item"
              :class="{ active: i === active }"
              :aria-current="i === active"
              tabindex="-1"
              @mousemove="active = i"
              @click="chooseRow(i)"
            >
              <span class="palette-label">{{ row.label }}</span>
              <span v-if="row.detail" class="palette-detail">{{ row.detail }}</span>
              <span v-if="row.hint" class="palette-hint">{{ row.hint }}</span>
              <kbd v-if="row.shortcut" class="palette-kbd">{{ row.shortcut }}</kbd>
            </button>
          </li>
          <li v-if="rows.length === 0" class="palette-empty">{{ emptyText }}</li>
        </ul>
        <p v-else class="palette-help">
          <kbd class="palette-kbd">Enter</kbd> to
          {{ pending?.prompt?.optional ? "go (empty shows all)" : "go" }} ·
          <kbd class="palette-kbd">Backspace</kbd> to go back
        </p>
      </dialog>
    </div>
  </Teleport>
</template>

<style scoped>
.palette-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  justify-content: center;
  align-items: flex-start;
  padding-top: 14vh;
  z-index: 1200; /* above modals (1000) and confirm dialogs (1100) */
}

.palette {
  position: static;
  display: block;
  margin: 0;
  padding: 0;
  color: var(--color-text);
  width: 90%;
  max-width: 560px;
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.6);
  overflow: hidden;
}

.palette-input-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--color-border);
}

.palette-chip {
  flex-shrink: 0;
  font-size: 12px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--color-surface);
  color: var(--color-primary);
  border: 1px solid var(--color-border);
}

.palette-input {
  flex: 1;
  min-width: 0;
  background: transparent;
  border: none;
  outline: none;
  color: var(--color-text);
  font-family: var(--font-sans);
  font-size: 15px;
}

.palette-input::placeholder {
  color: var(--color-text-muted);
}

.palette-list {
  list-style: none;
  margin: 0;
  padding: 6px;
  max-height: 340px;
  overflow-y: auto;
}

.palette-item {
  display: flex;
  width: 100%;
  border: none;
  background: transparent;
  font-family: var(--font-sans);
  text-align: left;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: var(--radius);
  font-size: 13px;
  cursor: pointer;
  color: var(--color-text);
}

.palette-item.active {
  background: var(--color-surface-hover);
  outline: 1px solid var(--color-primary-dim);
}

.palette-label {
  flex: 1;
}

.palette-detail {
  color: var(--color-text-muted);
  font-family: var(--font-mono);
  font-size: 11px;
  max-width: 55%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.palette-hint {
  color: var(--color-text-secondary);
}

.palette-kbd {
  font-family: var(--font-mono);
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  color: var(--color-text-secondary);
}

.palette-empty,
.palette-help {
  padding: 14px 16px;
  font-size: 13px;
  color: var(--color-text-secondary);
  margin: 0;
}
</style>
