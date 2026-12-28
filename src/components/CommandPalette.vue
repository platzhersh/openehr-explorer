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
import { invoke } from "@tauri-apps/api/core";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  filterChoices,
  filterCommands,
  paletteCommands,
  recentCommand,
  type PaletteAction,
  type PaletteChoice,
  type PaletteCommand,
} from "../lib/commandPalette";
import { isMacPlatform } from "../lib/navShortcuts";
import { useServerStore } from "../stores/server";
import { useQueryStore } from "../stores/query";
import { useTemplateStore } from "../stores/template";
import { useTourStore } from "../stores/tour";
import { TOURS } from "../lib/tours";
import { useInspectorStore } from "../stores/inspector";
import { useWhatsNewStore } from "../stores/whatsNew";
import { newCompositionRequest } from "../composables/useNewComposition";
import { useShortcutsDialog } from "../composables/useShortcutsDialog";
import { contextCommands } from "../composables/usePaletteCommands";
import { useSidebarCollapsed } from "../composables/useSidebarCollapsed";
import { clearRecent, recentItems } from "../composables/useRecentItems";
import { useAnalytics } from "../composables/useAnalytics";

const emit = defineEmits<{ close: [] }>();

const router = useRouter();
const serverStore = useServerStore();
const queryStore = useQueryStore();
const templateStore = useTemplateStore();
const tourStore = useTourStore();
const inspectorStore = useInspectorStore();
const whatsNewStore = useWhatsNewStore();
const shortcutsDialog = useShortcutsDialog();
// The control that had focus before the palette opened (setup runs before it takes focus).
const focusBeforePalette =
  document.activeElement instanceof HTMLElement ? document.activeElement : null;
const analytics = useAnalytics();
const sidebar = useSidebarCollapsed();

const input = ref<HTMLInputElement | null>(null);
const text = ref("");
const active = ref(0);
// Set while a command is asking for a value or a pick from its list.
const pending = ref<PaletteCommand | null>(null);
// Saved queries and templates are scoped to the active server, and their stores may
// still hold another server's list, so they are only offered once the current load is done.
const loadState = ref<"loading" | "ready" | "error">("loading");
// Bumped per load so a slow, superseded load can't overwrite the current picker's state.
let pickToken = 0;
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

// Tours whose screen needs no route params (composition/contribution tours sit on detail pages).
const NEEDS_PARAMS = new Set(["composition", "contribution"]);
const tourChoices: PaletteChoice[] = TOURS.filter((t) => !NEEDS_PARAMS.has(t.id)).map((t) => ({
  id: t.id,
  label: t.label,
}));

// Not a template id: template ids never contain a colon.
const UPLOAD_TEMPLATE = "action:upload-template";

const choices = computed<PaletteChoice[]>(() => {
  if (pending.value?.id === "composition:new") {
    if (loadState.value !== "ready") return [];
    // Without a template there is nothing to compose from: offer the way to get one.
    if (templateStore.templates.length === 0) {
      return [{ id: UPLOAD_TEMPLATE, label: "Upload a template", detail: "No templates yet" }];
    }
    return templateStore.templates.map((t) => ({
      id: t.template_id,
      label: t.template_id,
      detail: t.concept ?? undefined,
    }));
  }
  if (pending.value?.id === "tour:start") return tourChoices;
  if (pending.value?.id === "query:run") {
    if (loadState.value !== "ready") return [];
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
// Recently opened EHRs and templates on this server: the latest few lead the empty list,
// all of them are searchable.
const RECENT_SHOWN_EMPTY = 3;
const recentCommands = computed(() =>
  recentItems(serverStore.activeServerId).map((item) => recentCommand(item)),
);
// The current view's own commands come first, then recent items, then the global ones.
const matchedCommands = computed(() => {
  const recent = text.value.trim()
    ? recentCommands.value
    : recentCommands.value.slice(0, RECENT_SHOWN_EMPTY);
  return filterCommands(text.value, [...contextCommands(), ...recent, ...paletteCommands]);
});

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
    shortcut: c.shortcutKey
      ? shortcutLabel(c.shortcutKey, c.shortcutShift, c.shortcutBare)
      : undefined,
  }));
});

// Picks whose list is fetched when opened, with the noun used in their loading/error text.
const ASYNC_PICKS: Record<string, string | undefined> = {
  "query:run": "saved queries",
  "composition:new": "templates",
};

// A brief confirmation shown in place of the list, e.g. after copying the server URL.
const notice = ref<string | null>(null);
const showList = computed(() => !notice.value && (!pending.value || !!pending.value.pick));
const emptyText = computed(() => {
  const pick = pending.value?.pick;
  if (!pick) return "No matching commands";
  if (ASYNC_PICKS[pending.value?.id ?? ""] && loadState.value !== "ready") {
    const noun = ASYNC_PICKS[pending.value?.id ?? ""];
    return loadState.value === "loading" ? `Loading ${noun}…` : `Couldn't load ${noun}`;
  }
  return choices.value.length === 0 ? pick.empty : "No matching entries";
});
const stepLabel = computed(() => pending.value?.prompt?.label ?? pending.value?.pick?.label);
const stepPlaceholder = computed(
  () => pending.value?.prompt?.placeholder ?? pending.value?.pick?.placeholder,
);

const isMac = isMacPlatform();
function shortcutLabel(key: string, shift?: boolean, bare?: boolean): string {
  if (bare) return key;
  if (isMac) return `⌘${shift ? "⇧" : ""}${key}`;
  return `Ctrl+${shift ? "Shift+" : ""}${key}`;
}
const listId = "command-palette-list";

// Typing starts the list over at the top. When the list itself changes under an
// unchanged query (a view's commands come and go), keep the same command selected,
// or fall back to the top if it vanished, so Enter never runs a different one.
let lastText = text.value;
watch(
  () => rows.value.map((r) => r.key),
  (keys, previous) => {
    if (text.value !== lastText) {
      lastText = text.value;
      active.value = 0;
      return;
    }
    const selected = previous?.[active.value];
    const index = selected === undefined ? -1 : keys.indexOf(selected);
    active.value = index === -1 ? 0 : index;
  },
);

// Set when a view opened the palette to create a composition in a given EHR.
let composeEhrId: string | undefined;

onMounted(() => {
  input.value?.focus();
  const request = newCompositionRequest.value;
  const command = paletteCommands.find((c) => c.id === "composition:new");
  if (!request || !command) return;
  newCompositionRequest.value = null;
  composeEhrId = request.ehrId;
  void choose(command);
});

// The fixed command id only — never the typed value or the picked query/server.
function trackRun(command: PaletteCommand) {
  void analytics.track("command_palette_command_run", {
    command: command.analyticsId ?? command.id,
  });
}

const NOTICE_MS = 1100;
const DOCS_URL = "https://openehr-explorer.dev/docs.html";
const GUIDES_URL = "https://openehr-explorer.dev/guides.html";

async function perform(action: PaletteAction) {
  switch (action) {
    case "open-docs":
      await openUrl(DOCS_URL);
      void analytics.track("documentation_opened");
      break;
    case "open-guides":
      await openUrl(GUIDES_URL);
      void analytics.track("guides_opened");
      break;
    case "show-whats-new":
      whatsNewStore.showLatest();
      void analytics.track("whats_new_shown", {
        version: whatsNewStore.entries[0]?.version ?? "unknown",
        source: "palette",
      });
      break;
    case "reveal-config-dir":
      try {
        await revealItemInDir(await invoke<string>("get_config_dir"));
      } catch (e) {
        console.error("Failed to reveal the config folder:", e);
      }
      break;
    case "clear-recent":
      clearRecent();
      break;
    case "toggle-sidebar":
      sidebar.toggle();
      break;
    case "show-shortcuts":
      // The palette is about to unmount and its input with it; put focus back first so the
      // shortcuts dialog records the original control as its focus-return target.
      if (focusBeforePalette?.isConnected) focusBeforePalette.focus();
      shortcutsDialog.show();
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

/** Copies the active server's base URL and says so for a moment before closing. */
async function copyServerUrl() {
  const profile = serverStore.profiles.find((p) => p.id === serverStore.activeServerId);
  if (!profile) {
    notice.value = "No active server";
  } else {
    try {
      await navigator.clipboard.writeText(profile.base_url);
      notice.value = `Copied ${profile.base_url}`;
    } catch (e) {
      console.error("Failed to copy the server URL:", e);
      notice.value = "Couldn't copy to the clipboard";
    }
  }
  setTimeout(() => emit("close"), NOTICE_MS);
}

async function run(command: PaletteCommand, value = "") {
  if (command.action === "copy-server-url") {
    trackRun(command);
    await copyServerUrl();
    return;
  }
  emit("close");
  trackRun(command);
  if (command.externalUrl) await openUrl(command.externalUrl);
  if (command.run) await command.run();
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
  if (command.id === "tour:start") {
    await startTour(choice.id);
    return;
  }
  if (command.id === "composition:new") {
    if (choice.id === UPLOAD_TEMPLATE) {
      await router.push("/templates");
    } else if (composeEhrId) {
      await router.push({
        name: "compose-for-ehr",
        params: { templateId: choice.id, ehrId: composeEhrId },
      });
    } else if (command.to) await router.push(command.to(choice.id));
    return;
  }
  const saved = queryStore.savedQueries.find((q) => q.id === choice.id);
  if (!saved) return;
  queryStore.queryText = saved.query;
  if (command.to) await router.push(command.to(""));
}

/** Go to the tour's screen (global tours work anywhere), then replay it. */
async function startTour(tourId: string) {
  const routeName = TOURS.find((t) => t.id === tourId)?.routeNames[0];
  if (routeName && router.currentRoute.value.name !== routeName) {
    await router.push({ name: routeName });
    // Let the new view mount so the tour's targets exist.
    await nextTick();
  }
  tourStore.start(tourId);
}

async function loadPickChoices(commandId: string) {
  if (commandId === "query:run") {
    // Saved queries are a local file read, scoped to the active server.
    await queryStore.loadSavedQueries(serverStore.activeServerId ?? undefined);
  } else if (commandId === "composition:new") {
    const serverId = serverStore.activeServerId;
    if (!serverId) throw new Error("No active server");
    await templateStore.fetchTemplates(serverId);
    // The store swallows fetch errors into `error`; surface them here.
    if (templateStore.error) throw new Error(templateStore.error);
  }
}

async function choose(command: PaletteCommand) {
  if (!command.prompt && !command.pick) {
    void run(command);
    return;
  }
  pending.value = command;
  text.value = "";
  // The text watcher won't fire if the input was already empty.
  active.value = 0;
  if (ASYNC_PICKS[command.id]) {
    const token = ++pickToken;
    loadState.value = "loading";
    try {
      await loadPickChoices(command.id);
      if (token === pickToken) loadState.value = "ready";
    } catch (e) {
      console.error(`Failed to load ${ASYNC_PICKS[command.id]}:`, e);
      if (token === pickToken) loadState.value = "error";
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
        <output v-else-if="notice" class="palette-help">{{ notice }}</output>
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

/* The input is the palette's only control, so a ring around it is noise; mark focus on the row. */
.palette-input-row:focus-within {
  border-bottom-color: var(--color-primary);
}

/* Forced-colors mode swaps border colours for one system colour, so add a shape change. */
@media (forced-colors: active) {
  .palette-input-row:focus-within {
    outline: 2px solid Highlight;
    outline-offset: -2px;
  }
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
  display: block;
  padding: 14px 16px;
  font-size: 13px;
  color: var(--color-text-secondary);
  margin: 0;
}
</style>
