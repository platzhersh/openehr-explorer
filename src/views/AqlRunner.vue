<script setup lang="ts">
import { columnHeaders } from "../lib/aql/columns";
import { vListKeyboard } from "../directives/listKeyboard";
import { ref, computed, watch, onMounted } from "vue";
import { useRoute, useRouter } from "vue-router";
import { storeToRefs } from "pinia";
import { useServerStore } from "../stores/server";
import {
  DEFAULT_AQL_QUERY,
  useQueryStore,
  type SavedQuery,
  type StoredQuerySummary,
} from "../stores/query";
import { useTemplateStore } from "../stores/template";
import { useAnalytics } from "../composables/useAnalytics";
import { usePaletteCommands } from "../composables/usePaletteCommands";
import { parseCollection, serializeCollection } from "../lib/deepLink";
import FormatIcon from "../components/FormatIcon.vue";
import PlayIcon from "../components/PlayIcon.vue";
import SaveIcon from "../components/SaveIcon.vue";
import ShareIcon from "../components/ShareIcon.vue";
import { buildShareUrl, SharedQueryTooLargeError } from "../lib/shareLink";
import { bucketDurationMs, bucketRowCount } from "../lib/analyticsProps";
import { useVirtualList } from "../composables/useVirtualList";
import { isMacPlatform } from "../lib/navShortcuts";
import AqlEditor from "../components/AqlEditor.vue";
import TourReplayButton from "../components/TourReplayButton.vue";
import JsonViewer from "../components/JsonViewer.vue";
import DeleteButton from "../components/DeleteButton.vue";
import SearchableSelect, { type SearchableSelectOption } from "../components/SearchableSelect.vue";
import { extractAqlPathIndex, buildArchetypePathMap } from "../lib/aql/aqlPathIndex";
import type { AqlPathEntry } from "../lib/aql/aqlPathIndex";
import DismissibleError from "../components/DismissibleError.vue";
import CopyButton from "../components/CopyButton.vue";
import DownloadToast from "../components/DownloadToast.vue";
import EmptyState from "../components/EmptyState.vue";
import NoServerState from "../components/NoServerState.vue";
import DownloadIcon from "../components/DownloadIcon.vue";
import StoredQueryDeleteConfirmDialog from "../components/StoredQueryDeleteConfirmDialog.vue";
import { supportsStoredQueryDelete } from "../lib/storedQueryDelete";
import { useFileDownload } from "../composables/useFileDownload";

const analytics = useAnalytics();
const {
  toast: downloadToast,
  dismissToast: dismissDownloadToast,
  revealDownload,
  saveTextFile,
} = useFileDownload();

const route = useRoute();
const router = useRouter();
const serverStore = useServerStore();
const queryStore = useQueryStore();
const templateStore = useTemplateStore();

// Kept in the query store so the editor content survives navigation.
const { queryText } = storeToRefs(queryStore);
const saveName = ref("");
const showSaveDialog = ref(false);

// Context Template (Layer 3)
const contextTemplateId = ref<string | null>(null);
// One option per known template, keyed and labeled by its template_id.
const contextTemplateOptions = computed<SearchableSelectOption[]>(() =>
  templateStore.templates.map((t) => ({ value: t.template_id, label: t.template_id })),
);

// Resizable editor
const editorHeight = ref(240);
const isResizing = ref(false);

// Template path index for Layer 3 completions
const templatePaths = ref<Map<string, AqlPathEntry[]>>(new Map());
const allTemplatePaths = ref<AqlPathEntry[]>([]);

// Matches the editor's "Mod-Enter" binding: Cmd on macOS, Ctrl elsewhere.
const runShortcut = isMacPlatform() ? "Cmd+Enter" : "Ctrl+Enter";

// Reference to AqlEditor component
const editorRef = ref<InstanceType<typeof AqlEditor> | null>(null);

// Both query lists are virtualized (src/composables/useVirtualList.ts) — a
// server with hundreds/thousands of STORED_QUERY definitions used to render
// one .saved-item row per entry up front, which made switching to the AQL
// Runner (or to a server with many stored queries) slow and unresponsive.
// ROW_HEIGHT must match `.saved-item`'s fixed CSS height below.
const QUERY_ROW_HEIGHT = 34;
const savedListEl = ref<HTMLElement | null>(null);
const {
  onScroll: onSavedScroll,
  topPadding: savedTopPadding,
  bottomPadding: savedBottomPadding,
  visibleItems: visibleSavedQueries,
} = useVirtualList(
  computed(() => queryStore.savedQueries),
  savedListEl,
  { rowHeight: QUERY_ROW_HEIGHT },
);
const storedListEl = ref<HTMLElement | null>(null);
const {
  onScroll: onStoredScroll,
  topPadding: storedTopPadding,
  bottomPadding: storedBottomPadding,
  visibleItems: visibleStoredQueries,
} = useVirtualList(
  computed(() => queryStore.storedQueries),
  storedListEl,
  { rowHeight: QUERY_ROW_HEIGHT },
);

function retryStoredQueries() {
  if (serverStore.activeServerId) queryStore.loadStoredQueries(serverStore.activeServerId);
}

// Load data after component is mounted to avoid blocking render
onMounted(() => {
  if (!serverStore.activeServerId) return;

  // Load saved queries (local file read)
  queryStore.loadSavedQueries(serverStore.activeServerId).catch(console.error);

  // Load stored queries (server-side STORED_QUERY definitions)
  queryStore.loadStoredQueries(serverStore.activeServerId);

  // Load templates (network request for dropdown)
  templateStore.fetchTemplates(serverStore.activeServerId).catch(console.error);
});

// Reload when server changes
watch(
  () => serverStore.activeServerId,
  (serverId) => {
    if (serverId) {
      queryStore.loadSavedQueries(serverId).catch(console.error);
      queryStore.loadStoredQueries(serverId);
      templateStore.fetchTemplates(serverId).catch(console.error);
      queryStore.clearSelectedStoredQuery();
    }
  },
);

// Stored query (server-side) selection + execution
const selectedStoredParams = ref<Record<string, string>>({});

const storedQueryParamNames = computed(() => {
  const q = queryStore.selectedStoredQuery?.q ?? "";
  const names = new Set<string>();
  const re = /\$([a-zA-Z_]\w*)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(q))) names.add(m[1]);
  return Array.from(names);
});

async function selectStoredQuery(sq: StoredQuerySummary) {
  if (!serverStore.activeServerId) return;
  const isSame =
    queryStore.selectedStoredQuery?.qualified_query_name === sq.qualified_query_name &&
    queryStore.selectedStoredQuery?.version === sq.version;
  if (isSame) {
    queryStore.clearSelectedStoredQuery();
    return;
  }
  selectedStoredParams.value = {};
  await queryStore.loadStoredQueryDefinition(
    serverStore.activeServerId,
    sq.qualified_query_name,
    sq.version,
  );
  void analytics.track("aql_stored_query_viewed");
}

// Deleting a stored query version (vendor admin API, ADR-0030): only offered where the
// route is known and the query has a version.
const canDeleteStoredQuery = computed(() =>
  supportsStoredQueryDelete(
    serverStore.activeServer?.server_type,
    queryStore.selectedStoredQuery?.version,
  ),
);
const showStoredDeleteConfirm = ref(false);
const deletingStored = ref(false);
const storedDeleteError = ref<string | null>(null);

function askDeleteStoredQuery() {
  storedDeleteError.value = null;
  showStoredDeleteConfirm.value = true;
}

async function confirmDeleteStoredQuery() {
  const serverId = serverStore.activeServerId;
  const selected = queryStore.selectedStoredQuery;
  if (!serverId || !selected?.version) return;
  deletingStored.value = true;
  storedDeleteError.value = null;
  try {
    await queryStore.deleteStoredQuery(serverId, selected.qualified_query_name, selected.version);
    void analytics.track("aql_stored_query_deleted", { outcome: "success" });
    showStoredDeleteConfirm.value = false;
    queryStore.clearSelectedStoredQuery();
    await queryStore.loadStoredQueries(serverId);
  } catch (e) {
    storedDeleteError.value = String(e);
    void analytics.track("aql_stored_query_deleted", { outcome: "error" });
  } finally {
    deletingStored.value = false;
  }
}

async function runStoredQuery() {
  if (!serverStore.activeServerId || !queryStore.selectedStoredQuery) return;
  const parameters: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(selectedStoredParams.value)) {
    if (value.trim() !== "") parameters[key] = value;
  }
  await queryStore.executeStoredQuery(
    serverStore.activeServerId,
    queryStore.selectedStoredQuery.qualified_query_name,
    queryStore.selectedStoredQuery.version,
    parameters,
  );
  // Feature-adoption ping only — NEVER include the query name or parameters.
  void analytics.track("aql_stored_query_executed");
}

// Build path index when context template changes
let pathIndexRun = 0;
watch(contextTemplateId, async (templateId) => {
  const run = ++pathIndexRun;
  if (!templateId || !serverStore.activeServerId) {
    templatePaths.value = new Map();
    allTemplatePaths.value = [];
    return;
  }

  await templateStore.fetchWebTemplate(serverStore.activeServerId, templateId);
  // The selection changed, or was cleared, while this template was loading.
  if (run !== pathIndexRun) return;

  if (templateStore.selectedWebTemplate) {
    allTemplatePaths.value = extractAqlPathIndex(templateStore.selectedWebTemplate);
    templatePaths.value = buildArchetypePathMap(templateStore.selectedWebTemplate);
  }
});

async function runQuery() {
  if (!serverStore.activeServerId || !queryText.value.trim()) return;
  const startedAt = performance.now();
  await queryStore.executeAql(serverStore.activeServerId, queryText.value);
  const duration = bucketDurationMs(performance.now() - startedAt);
  // Feature-adoption ping only — NEVER include the query text itself. Result
  // size and duration are bucketed, never exact.
  if (queryStore.error) {
    void analytics.track("aql_executed", { outcome: "error", duration });
  } else {
    void analytics.track("aql_executed", {
      outcome: "success",
      row_count: bucketRowCount(queryStore.result?.rows.length ?? 0),
      duration,
    });
  }
}

// Command palette hand-off ("Run saved query"): the query is already in the
// editor; `?run=1` executes it once, then the param is dropped so a reload
// doesn't run it again.
watch(
  () => route.query.run,
  (run) => {
    if (run === undefined) return;
    const { run: _consumed, ...rest } = route.query;
    void router.replace({ query: rest });
    void runQuery();
  },
  { immediate: true },
);

const exportError = ref<string | null>(null);
const shareState = ref<"idle" | "copied" | "failed" | "toolong">("idle");
let shareTimer: ReturnType<typeof setTimeout> | undefined;

// The link holds the query text only: no server, credentials or results (OEH-176).
async function shareQuery() {
  if (!queryText.value.trim()) return;
  try {
    await navigator.clipboard.writeText(await buildShareUrl({ aql: queryText.value }));
    shareState.value = "copied";
    void analytics.track("aql_query_shared");
  } catch (error) {
    shareState.value = error instanceof SharedQueryTooLargeError ? "toolong" : "failed";
  }
  clearTimeout(shareTimer);
  shareTimer = setTimeout(() => (shareState.value = "idle"), 2500);
}

function formatQuery() {
  editorRef.value?.format();
}

async function saveCurrentQuery() {
  if (!saveName.value.trim()) return;
  const query: SavedQuery = {
    id: crypto.randomUUID(),
    name: saveName.value,
    query: queryText.value,
    server_id: serverStore.activeServerId,
    created_at: new Date().toISOString(),
  };
  await queryStore.saveQuery(query);
  showSaveDialog.value = false;
  saveName.value = "";
  // Count only — never the query name or body.
  void analytics.track("aql_query_saved");
}

function loadExampleQuery() {
  queryText.value = DEFAULT_AQL_QUERY;
}

function loadQuery(query: SavedQuery) {
  queryText.value = query.query;
  void analytics.track("aql_query_loaded");
}

async function deleteSavedQuery(id: string) {
  await queryStore.deleteSavedQuery(id);
  void analytics.track("aql_query_deleted");
}

function cellToString(cell: unknown): string {
  if (cell === null || cell === undefined) return "";
  return typeof cell === "string" ? cell : JSON.stringify(cell);
}

const resultHeaders = computed(() => columnHeaders(queryStore.result?.columns ?? []));

// The path behind an alias. Nothing to add when the header already is the path.
function pathTooltip(column: number): string | undefined {
  const path = queryStore.result?.columns[column]?.path;
  return path && path !== resultHeaders.value[column] ? path : undefined;
}

type ResultFormat = "csv" | "json" | "tsv";

function serializeResults(format: ResultFormat): string | null {
  const result = queryStore.result;
  if (!result) return null;

  const headers = columnHeaders(result.columns);
  if (format === "csv") {
    const quote = (cell: unknown) => `"${cellToString(cell).replace(/"/g, '""')}"`;
    const rows = result.rows.map((row, idx) => [String(idx + 1), ...row.map(quote)].join(","));
    return [["#", ...headers].join(","), ...rows].join("\n");
  }
  if (format === "tsv") {
    // Tabs/newlines inside a cell would break the grid when pasted into a spreadsheet.
    const clean = (cell: unknown) => cellToString(cell).replace(/[\t\r\n]+/g, " ");
    const rows = result.rows.map((row) => row.map(clean).join("\t"));
    return [headers.join("\t"), ...rows].join("\n");
  }
  // Array of objects keyed by column header, keeping nested values as-is.
  const objects = result.rows.map((row) =>
    Object.fromEntries(headers.map((h, i) => [h, row[i] ?? null])),
  );
  return JSON.stringify(objects, null, 2);
}

async function exportResults(format: "csv" | "json") {
  const content = serializeResults(format);
  if (content === null) return;

  // Native Save As: anchor/Blob downloads are silently ignored by the Tauri
  // webview, which is why export used to do nothing.
  const path = await saveTextFile(content, {
    defaultFileName: `aql_results.${format}`,
    filterName: format === "csv" ? "CSV Files" : "JSON Files",
    extensions: [format],
  });
  // Feature-usage signal only — row counts intentionally omitted because
  // they correlate with dataset size on customer servers.
  if (path) void analytics.track("aql_results_exported");
}

// Writes the saved queries as an `openehr-explorer.json` collection (OEH-179): the
// file a team commits to git, and what the "Open in openEHR Explorer" badge imports.
async function exportCollection() {
  if (queryStore.savedQueries.length === 0) return;
  const content = serializeCollection("Query collection", queryStore.savedQueries);
  // Don't write a file the importer would reject: an empty query, too many
  // queries or an oversized file would fail the whole import for a teammate.
  if (!parseCollection(content)) {
    exportError.value =
      "Can't export: every saved query needs a name and a query (up to 20,000 characters), and a collection holds at most 200 queries.";
    return;
  }
  // Import strips invisible characters (zero-width, bidi marks) from query text,
  // so a query holding one would change silently for every teammate. Refuse and name it.
  const imported = parseCollection(content);
  const altered = queryStore.savedQueries.find((q, i) => imported?.queries[i]?.query !== q.query);
  if (altered) {
    exportError.value = `Can't export "${altered.name}": its query contains invisible or control characters that the import would remove. Delete them (or retype the query) and export again.`;
    return;
  }
  exportError.value = null;
  const path = await saveTextFile(content, {
    defaultFileName: "openehr-explorer.json",
    filterName: "Query collection",
    extensions: ["json"],
  });
  if (path) void analytics.track("aql_collection_exported");
}

// Tab-separated so it pastes straight into Excel / Google Sheets as a grid.
const copyResultsText = () => serializeResults("tsv");

function formatCellValue(value: unknown): string {
  if (value === null || value === undefined) return "";
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
}

const isComplex = (value: unknown): boolean => typeof value === "object" && value !== null;

// Resize drag handle
function startResize(event: MouseEvent) {
  event.preventDefault();
  isResizing.value = true;
  const startY = event.clientY;
  const startHeight = editorHeight.value;

  function onMouseMove(e: MouseEvent) {
    const delta = e.clientY - startY;
    const newHeight = Math.max(120, startHeight + delta);
    editorHeight.value = newHeight;
  }

  function onMouseUp() {
    isResizing.value = false;
    document.removeEventListener("mousemove", onMouseMove);
    document.removeEventListener("mouseup", onMouseUp);
  }

  document.addEventListener("mousemove", onMouseMove);
  document.addEventListener("mouseup", onMouseUp);
}

const editorStyle = computed(() => ({
  height: `${editorHeight.value}px`,
}));

// Ctrl/Cmd+K quick actions that only apply while the AQL Runner is open.
usePaletteCommands(() => [
  {
    id: "aql:run",
    label: "AQL: Run query",
    keywords: ["execute", "query", "aql"],
    run: () => runQuery(),
  },
  {
    id: "aql:format",
    label: "AQL: Format query",
    keywords: ["prettify", "beautify", "indent", "query"],
    run: formatQuery,
  },
  {
    id: "aql:save",
    label: "AQL: Save query",
    keywords: ["store", "bookmark", "query"],
    run: () => {
      showSaveDialog.value = true;
    },
  },
  {
    id: "aql:share",
    label: "AQL: Copy share link",
    keywords: ["url", "link", "clipboard", "query"],
    run: shareQuery,
  },
  {
    id: "aql:clear",
    label: "AQL: Clear editor",
    keywords: ["empty", "reset", "query"],
    run: () => {
      queryText.value = "";
    },
  },
  ...(queryStore.result
    ? [
        {
          id: "aql:export-csv",
          label: "AQL: Export results as CSV",
          keywords: ["download", "save", "results", "table"],
          run: () => exportResults("csv"),
        },
        {
          id: "aql:export-json",
          label: "AQL: Export results as JSON",
          keywords: ["download", "save", "results"],
          run: () => exportResults("json"),
        },
      ]
    : []),
]);
</script>

<template>
  <div class="aql-runner">
    <div class="runner-layout">
      <!-- Left: Saved queries -->
      <div class="saved-panel" data-tour="aql-saved-queries">
        <div class="panel-header">
          <h3>Saved Queries <span class="panel-header-qualifier">(local)</span></h3>
          <button
            v-if="queryStore.savedQueries.length > 0"
            type="button"
            class="btn btn-sm"
            data-tooltip="Save these queries as openehr-explorer.json, to commit to git and share"
            @click="exportCollection"
          >
            Export
          </button>
        </div>
        <p v-if="exportError" class="export-error" role="alert">{{ exportError }}</p>
        <div ref="savedListEl" v-list-keyboard class="saved-list" @scroll="onSavedScroll">
          <div
            class="saved-list-inner"
            :style="{
              paddingTop: `${savedTopPadding}px`,
              paddingBottom: `${savedBottomPadding}px`,
            }"
          >
            <div v-for="sq in visibleSavedQueries" :key="sq.id" class="saved-item">
              <button
                type="button"
                class="saved-name row-action"
                data-list-item
                @click="loadQuery(sq)"
              >
                {{ sq.name }}
              </button>
              <DeleteButton
                class="row-control"
                title="Delete saved query"
                @click.stop="deleteSavedQuery(sq.id)"
              />
            </div>
          </div>
          <EmptyState
            v-if="queryStore.savedQueries.length === 0"
            title="No saved queries yet"
            description="Saved queries stay on this computer."
          >
            <template #actions>
              <button
                v-if="queryText.trim()"
                type="button"
                class="btn btn-sm"
                @click="showSaveDialog = true"
              >
                Save current query
              </button>
              <button v-else type="button" class="btn btn-sm" @click="loadExampleQuery">
                Load example query
              </button>
            </template>
          </EmptyState>
        </div>

        <div class="panel-header" data-tour="aql-stored-queries">
          <h3>Stored Queries <span class="panel-header-qualifier">(server)</span></h3>
        </div>
        <div ref="storedListEl" v-list-keyboard class="saved-list" @scroll="onStoredScroll">
          <EmptyState v-if="queryStore.storedQueriesLoading" quiet title="Loading…" />
          <div
            v-else-if="queryStore.storedQueriesError"
            class="error-msg stored-error"
            role="alert"
          >
            <span>Failed to load stored queries: {{ queryStore.storedQueriesError }}</span>
            <button type="button" class="btn" @click="retryStoredQueries">Retry</button>
          </div>
          <template v-else>
            <div
              class="saved-list-inner"
              :style="{
                paddingTop: `${storedTopPadding}px`,
                paddingBottom: `${storedBottomPadding}px`,
              }"
            >
              <div
                v-for="sq in visibleStoredQueries"
                :key="sq.qualified_query_name + (sq.version || '')"
                class="saved-item"
                :class="{
                  active:
                    queryStore.selectedStoredQuery?.qualified_query_name ===
                      sq.qualified_query_name &&
                    queryStore.selectedStoredQuery?.version === sq.version,
                }"
              >
                <button
                  type="button"
                  class="saved-name row-action"
                  data-list-item
                  :data-tooltip="sq.qualified_query_name"
                  @click="selectStoredQuery(sq)"
                >
                  <span class="stored-name">{{ sq.qualified_query_name }}</span>
                  <span v-if="sq.version" class="stored-version">v{{ sq.version }}</span>
                </button>
              </div>
            </div>
            <EmptyState
              v-if="queryStore.storedQueries.length === 0"
              quiet
              title="No stored queries on this server."
            />
          </template>
        </div>
      </div>

      <!-- Main area -->
      <div class="main-area">
        <!-- Stored query detail / execute panel -->
        <div
          v-if="
            queryStore.selectedStoredQuery ||
            queryStore.selectedStoredQueryLoading ||
            queryStore.selectedStoredQueryError
          "
          class="stored-query-panel"
        >
          <div v-if="queryStore.selectedStoredQueryLoading" class="stored-query-status">
            Loading definition…
          </div>
          <div v-else-if="queryStore.selectedStoredQueryError" class="stored-query-header">
            <span class="error-msg">{{ queryStore.selectedStoredQueryError }}</span>
            <button type="button" class="btn btn-sm" @click="queryStore.clearSelectedStoredQuery">
              Close
            </button>
          </div>
          <template v-else-if="queryStore.selectedStoredQuery">
            <div class="stored-query-header">
              <h3>
                {{ queryStore.selectedStoredQuery.qualified_query_name }}
                <span v-if="queryStore.selectedStoredQuery.version" class="stored-version">
                  v{{ queryStore.selectedStoredQuery.version }}
                </span>
                <span class="stored-version stored-readonly">Read-only</span>
              </h3>
              <div class="stored-query-header-actions">
                <button
                  v-if="canDeleteStoredQuery"
                  type="button"
                  class="btn btn-sm"
                  data-tooltip="Delete this version"
                  data-tooltip-desc="Permanently removes it from the server (admin rights needed)"
                  @click="askDeleteStoredQuery"
                >
                  Delete
                </button>
                <button
                  type="button"
                  class="btn btn-sm"
                  @click="queryStore.clearSelectedStoredQuery"
                >
                  Close
                </button>
              </div>
            </div>
            <div class="stored-query-aql">
              <AqlEditor :model-value="queryStore.selectedStoredQuery.q ?? ''" read-only />
            </div>
            <div v-if="storedQueryParamNames.length" class="stored-query-params">
              <div v-for="p in storedQueryParamNames" :key="p" class="stored-query-param">
                <label :for="`stored-param-${p}`">${{ p }}</label>
                <input
                  :id="`stored-param-${p}`"
                  class="input"
                  v-model="selectedStoredParams[p]"
                  :placeholder="`Value for $${p}`"
                />
              </div>
            </div>
            <div class="stored-query-actions">
              <button type="button" class="btn btn-sm btn-primary" @click="runStoredQuery">
                <PlayIcon />
                Execute
              </button>
            </div>
          </template>
        </div>

        <!-- Editor -->
        <div class="editor-section">
          <div class="editor-header">
            <h2>AQL Query</h2>
            <div class="editor-actions">
              <TourReplayButton tour-id="aql" view-label="AQL Runner" />
              <button
                type="button"
                class="btn btn-sm"
                data-tour="aql-format"
                @click="formatQuery"
                data-tooltip="Format query (Shift+Alt+F)"
              >
                <FormatIcon />
                Format
              </button>
              <button type="button" class="btn btn-sm" @click="showSaveDialog = !showSaveDialog">
                <SaveIcon />
                Save
              </button>
              <button
                type="button"
                class="btn btn-sm"
                data-tooltip="Copy a link to this query (the query text only, no server or results)"
                @click="shareQuery"
              >
                <ShareIcon />
                {{
                  shareState === "copied"
                    ? "Link copied"
                    : shareState === "toolong"
                      ? "Query too long to share"
                      : shareState === "failed"
                        ? "Copy failed"
                        : "Share"
                }}
              </button>
              <button
                type="button"
                class="btn btn-sm btn-primary"
                data-tour="aql-run"
                @click="runQuery"
              >
                <PlayIcon />
                Run ({{ runShortcut }})
              </button>
            </div>
          </div>

          <div v-if="showSaveDialog" class="save-dialog">
            <input
              class="input"
              v-model="saveName"
              placeholder="Query name..."
              @keydown.enter="saveCurrentQuery"
            />
            <button type="button" class="btn btn-sm btn-primary" @click="saveCurrentQuery">
              Save
            </button>
            <button type="button" class="btn btn-sm" @click="showSaveDialog = false">Cancel</button>
          </div>

          <!-- Context Template selector (Layer 3) -->
          <div class="context-template-bar" data-tour="aql-context-template">
            <SearchableSelect
              v-model="contextTemplateId"
              class="context-template-select"
              label="Context Template"
              :options="contextTemplateOptions"
              placeholder="— No template context —"
              search-placeholder="Search templates..."
              clearable
            />
          </div>

          <div class="editor-wrapper" :style="editorStyle">
            <AqlEditor
              ref="editorRef"
              v-model="queryText"
              :template-paths="templatePaths"
              :all-template-paths="allTemplatePaths"
              @execute="runQuery"
            />
          </div>

          <!-- Resize handle -->
          <div class="resize-handle" @mousedown="startResize">
            <div class="resize-grip"></div>
          </div>
        </div>

        <!-- Results -->
        <div class="results-section">
          <div v-if="queryStore.loading" class="loading">Executing query...</div>
          <DismissibleError v-else-if="queryStore.error" @dismiss="queryStore.error = null">{{
            queryStore.error
          }}</DismissibleError>
          <div v-else-if="queryStore.result" class="results">
            <div class="results-header">
              <span class="results-info">
                {{ queryStore.result.total_count }} rows in
                {{ queryStore.result.execution_time_ms }}ms
              </span>
              <div class="export-actions">
                <CopyButton
                  :text="copyResultsText"
                  title="Copy results (tab-separated, pastes into spreadsheets)"
                  size="md"
                  variant="bordered"
                  @copied="analytics.track('aql_results_copied')"
                />
                <button type="button" class="btn btn-sm" @click="exportResults('csv')">
                  <DownloadIcon />
                  Export CSV
                </button>
                <button type="button" class="btn btn-sm" @click="exportResults('json')">
                  <DownloadIcon />
                  Export JSON
                </button>
              </div>
            </div>

            <div class="results-table-wrapper">
              <table class="results-table">
                <thead>
                  <tr>
                    <th class="row-number-header">#</th>
                    <th
                      v-for="(header, i) in resultHeaders"
                      :key="header"
                      :data-tooltip="pathTooltip(i)"
                    >
                      {{ header }}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="(row, i) in queryStore.result.rows" :key="i">
                    <td class="row-number-cell">{{ i + 1 }}</td>
                    <td v-for="(cell, j) in row" :key="j">
                      <details v-if="isComplex(cell)">
                        <summary class="cell-summary">
                          {{ JSON.stringify(cell).substring(0, 40) }}...
                        </summary>
                        <div class="cell-detail">
                          <JsonViewer :value="cell" :show-line-numbers="false" />
                        </div>
                      </details>
                      <span v-else>{{ formatCellValue(cell) }}</span>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>

          <NoServerState v-else-if="!serverStore.activeServerId" purpose="to run queries on it." />
          <EmptyState
            v-else
            title="No results yet"
            :description="`Run the query to see its rows here (${runShortcut}).`"
          >
            <template #actions>
              <button v-if="queryText.trim()" type="button" class="btn" @click="runQuery">
                Run query
              </button>
              <button v-else type="button" class="btn" @click="loadExampleQuery">
                Load example query
              </button>
            </template>
          </EmptyState>
        </div>
      </div>
    </div>

    <DownloadToast
      :toast="downloadToast"
      @reveal="revealDownload"
      @dismiss="dismissDownloadToast"
    />

    <StoredQueryDeleteConfirmDialog
      v-if="showStoredDeleteConfirm && queryStore.selectedStoredQuery?.version"
      :query-name="queryStore.selectedStoredQuery.qualified_query_name"
      :version="queryStore.selectedStoredQuery.version"
      :server-name="serverStore.activeServer?.name ?? null"
      :error="storedDeleteError"
      :busy="deletingStored"
      @confirm="confirmDeleteStoredQuery"
      @cancel="showStoredDeleteConfirm = false"
    />
  </div>
</template>

<style scoped>
.aql-runner {
  height: 100%;
}

.runner-layout {
  display: flex;
  height: 100%;
}

.saved-panel {
  width: 220px;
  min-width: 220px;
  border-right: 1px solid var(--color-border);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 16px;
  border-bottom: 1px solid var(--color-border);
}
.panel-header h3 {
  font-size: 13px;
  font-weight: 600;
}
.panel-header-qualifier {
  font-weight: 400;
  font-size: 11px;
  color: var(--color-text-muted);
}

/* Each list gets an equal, independently-scrolling share of the panel
   (rather than one shared panel-level scrollbar) so a long "Stored Queries"
   list — potentially hundreds/thousands of server-defined queries — doesn't
   push the "Saved Queries" section out of view above it. Virtualized via
   useVirtualList, so `.saved-list-inner`'s padding stands in for rows
   scrolled out of the rendered window. */
.saved-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.saved-list-inner {
  display: flex;
  flex-direction: column;
}

.saved-item {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  box-sizing: border-box;
  height: 34px;
  padding: 0 16px;
  border-bottom: 1px solid var(--color-border);
  cursor: pointer;
  transition: background 0.15s;
}
.saved-item:hover {
  background: var(--color-surface);
}
.saved-item.active {
  background: var(--color-surface-selected);
}
.saved-name {
  display: flex;
  align-items: center;
  min-width: 0;
  font-size: 13px;
}
.stored-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stored-version {
  flex-shrink: 0;
  margin-left: 6px;
  padding: 1px 6px;
  font-size: 10px;
  font-weight: 600;
  color: var(--color-text-muted);
  background: var(--color-bg-secondary);
  border-radius: var(--radius);
}

/* Stored query (server-side) detail / execute panel */
.stored-query-panel {
  flex-shrink: 0;
  padding: 12px 24px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-surface);
}
.stored-query-status {
  font-size: 13px;
  color: var(--color-text-secondary);
}
.stored-query-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
}
.stored-query-header-actions {
  display: flex;
  gap: 8px;
}

.stored-query-header h3 {
  font-size: 14px;
  font-weight: 600;
}
.stored-query-aql {
  margin: 0 0 8px;
  max-height: 160px;
  overflow-y: auto;
  /* Same surface as the panel (no dark inset like an input) so it reads as
     display-only rather than editable. */
  background: var(--color-surface-hover);
  border: 1px dashed var(--color-border);
  border-radius: var(--radius);
  cursor: default;
}
/* Let the read-only editor size to its content instead of AqlEditor's
   120px minimum; the wrapper above scrolls past 160px. */
.stored-query-aql :deep(.codemirror-container) {
  min-height: 0;
  height: auto;
  overflow: visible;
}
.stored-query-aql :deep(.cm-editor) {
  background: transparent;
}
.stored-query-aql :deep(.cm-content) {
  padding: 8px 0;
}
.stored-query-params {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 8px;
}
.stored-query-param {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 160px;
}
.stored-query-param label {
  font-size: 11px;
  font-weight: 500;
  color: var(--color-text-muted);
  font-family: var(--font-mono);
}
.stored-query-actions {
  display: flex;
  justify-content: flex-end;
}

.main-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.editor-section {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
}

.editor-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 12px 24px;
  border-bottom: 1px solid var(--color-border);
}
.editor-header h2 {
  font-size: 16px;
  font-weight: 600;
}
.editor-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  margin-left: auto;
  gap: 8px;
}

.save-dialog {
  display: flex;
  gap: 8px;
  padding: 8px 24px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-surface);
}
.save-dialog .input {
  flex: 1;
}

/* Context Template bar */
.context-template-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 24px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-bg-secondary);
}

.context-template-select {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: 1;
  min-width: 0;
}

.context-template-select :deep(.searchable-select-label) {
  flex-shrink: 0;
  margin-bottom: 0;
  font-size: 11px;
  font-weight: 500;
  color: var(--color-text-muted);
  white-space: nowrap;
  cursor: pointer;
}

.context-template-select :deep(.searchable-select-control) {
  flex: 1;
  min-width: 0;
  padding: 3px 8px;
  font-size: 12px;
  font-family: var(--font-mono);
  background: var(--color-bg);
}

.context-template-select :deep(.searchable-select-control.no-selection) {
  border-style: dashed;
}

.editor-wrapper {
  background: var(--color-bg);
  overflow: hidden;
}

/* Resize handle */
.resize-handle {
  height: 6px;
  cursor: ns-resize;
  background: var(--color-bg-secondary);
  border-top: 1px solid var(--color-border);
  border-bottom: 1px solid var(--color-border);
  display: flex;
  align-items: center;
  justify-content: center;
}

.resize-grip {
  width: 32px;
  height: 2px;
  border-radius: 1px;
  background: var(--color-text-muted);
  opacity: 0.4;
}

.resize-handle:hover .resize-grip {
  opacity: 0.8;
}

.results-section {
  flex: 1;
  overflow: auto;
}

.results-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 24px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-bg);
  position: sticky;
  top: 0;
  z-index: 1;
}
.export-actions {
  display: flex;
  gap: 8px;
}
.results-info {
  font-size: 12px;
  color: var(--color-text-secondary);
}

.results-table-wrapper {
  overflow: auto;
}

.results-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}
.results-table th {
  padding: 8px 16px;
  text-align: left;
  font-weight: 600;
  font-size: 12px;
  color: var(--color-text-secondary);
  background: var(--color-surface);
  border-bottom: 2px solid var(--color-border);
  position: sticky;
  top: 0;
  z-index: 1;
}
.results-table .row-number-header {
  width: 60px;
  text-align: center;
  background: var(--color-bg-secondary);
}
.results-table td {
  padding: 6px 16px;
  border-bottom: 1px solid var(--color-border);
  font-family: var(--font-mono);
  font-size: 12px;
  max-width: 400px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.results-table .row-number-cell {
  text-align: center;
  color: var(--color-text-muted);
  background: var(--color-bg-secondary);
  font-weight: 600;
  position: sticky;
  left: 0;
}
.results-table tr:hover td {
  background: var(--color-surface);
}
.results-table tr:hover .row-number-cell {
  background: var(--color-bg-secondary);
}

.cell-summary {
  cursor: pointer;
  color: var(--color-text-secondary);
}
.cell-detail {
  margin-top: 8px;
  font-size: 11px;
  max-height: 200px;
  overflow-y: auto;
}
.export-error {
  margin: 0;
  padding: 8px 12px;
  font-size: 12px;
  color: var(--color-error);
}

.stored-error {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  margin: 8px;
  overflow-wrap: anywhere;
}
</style>
