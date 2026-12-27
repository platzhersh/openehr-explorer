<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from "vue";
import { storeToRefs } from "pinia";
import {
  useInspectorStore,
  extractPath,
  formatTimestamp,
  entryStatusClass,
  entryStatusLabel,
  methodClass,
} from "../stores/inspector";
import type { DrawerState, RequestLogEntry } from "../stores/inspector";
import { useAnalytics } from "../composables/useAnalytics";
import { useTourStore } from "../stores/tour";
import JsonTreeNode from "./JsonTreeNode.vue";
import JsonViewer from "./JsonViewer.vue";
import XmlViewer from "./XmlViewer.vue";
import CodeViewer from "./CodeViewer.vue";
import BashViewer from "./BashViewer.vue";
import { generateSnippet, SNIPPET_LANGUAGES, type SnippetLanguage } from "../lib/snippets";
import { useSettingsStore } from "../stores/settings";
import CompassIcon from "./CompassIcon.vue";
import TrashIcon from "./TrashIcon.vue";
import ConfirmDialog from "./ConfirmDialog.vue";
import DrawerStateIcon from "./DrawerStateIcon.vue";
import CopyButton from "./CopyButton.vue";
import { useModifierHeld } from "../composables/useModifierHeld";
import { isMacPlatform } from "../lib/navShortcuts";
import ReadableTime from "./ReadableTime.vue";

const DRAWER_STATES: { state: DrawerState; label: string }[] = [
  { state: "collapsed", label: "Collapse" },
  { state: "half", label: "Half height" },
  { state: "expanded", label: "Full height" },
];

const store = useInspectorStore();
// Shortcut hint shown on the header while Cmd/Ctrl is held (OEH-98).
const isMac = isMacPlatform();
const inspectorShortcutLabel = isMac ? "⌘⇧I" : "Ctrl+Shift+I";
const { held: modifierHeld } = useModifierHeld(isMac);
const analytics = useAnalytics();
const tourStore = useTourStore();

// Shared with the command palette, which can toggle the drawer and ask to clear it.
const { drawerState, clearRequested } = storeToRefs(store);
const detailTab = ref<"request" | "response">("response");
const bodyViewTab = ref(localStorage.getItem("inspector-body-tab") || "tree");
const treeSearch = ref("");
const showClearConfirm = ref(false);
const flatFilter = ref("");

// Persist drawer state. The `watch` callback only fires on mutations,
// not on the initial read from localStorage, so we don't emit an
// `inspector_toggled` event on every app launch. `state` is a fixed enum
// ("collapsed" | "half" | "expanded"), safe to send as a prop.
watch(drawerState, (s) => {
  localStorage.setItem("inspector-drawer-state", s);
  void analytics.track("inspector_toggled", { state: s });
});
watch(bodyViewTab, (t) => localStorage.setItem("inspector-body-tab", t));

// Auto-scroll log when new entry arrives
const logListRef = ref<HTMLElement | null>(null);
watch(
  () => store.entries.length,
  async () => {
    await nextTick();
    if (logListRef.value) {
      logListRef.value.scrollTop = 0;
    }
  },
);

// Keyboard shortcut: Ctrl+Shift+I (Inspector)
function handleKeydown(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.shiftKey && (e.key === "I" || e.key === "i")) {
    e.preventDefault();
    toggleDrawer();
  }
}

onMounted(() => {
  document.addEventListener("keydown", handleKeydown);
});

onUnmounted(() => {
  document.removeEventListener("keydown", handleKeydown);
});

function toggleDrawer() {
  store.cycleDrawer();
}

// "Clear Request Inspector history" from the command palette: same confirmation as the Clear button.
watch(clearRequested, (requested) => {
  if (!requested) return;
  clearRequested.value = false;
  showClearConfirm.value = true;
});

function setDrawerState(state: DrawerState) {
  drawerState.value = state;
}

// The inspector tour (see `src/lib/tours.ts`) is manual-only, not route-aware
// — the panel is global, not tied to one screen. Its later steps target
// content that only renders while the drawer is open, so make sure it's
// expanded before handing off to the tour overlay.
function replayTour() {
  void analytics.track("tour_replayed", { tour_id: "inspector" });
  if (drawerState.value === "collapsed") drawerState.value = "half";
  tourStore.start("inspector");
}

const drawerHeight = computed(() => {
  switch (drawerState.value) {
    case "collapsed":
      return "32px";
    case "half":
      return "40vh";
    case "expanded":
      return "calc(100vh - 32px)";
    default:
      return "32px";
  }
});

const selected = computed(() => store.selectedEntry);

// Parse body JSON. Returns `undefined` on an empty/missing body or a parse
// failure — distinct from a legitimately parsed `null`/`false`/`0`/`""`,
// none of which JSON.parse can ever produce for those inputs, so callers can
// tell "not JSON" apart from "JSON, and it happens to be falsy".
function tryParseJson(body: string | null): unknown {
  if (!body) return undefined;
  try {
    return JSON.parse(body);
  } catch {
    return undefined;
  }
}

// Check if response is XML
function isXmlResponse(entry: RequestLogEntry | null): boolean {
  if (!entry) return false;
  const contentType = entry.response_headers["content-type"] || "";
  return contentType.includes("application/xml") || contentType.includes("text/xml");
}

// Check if response is HTML (e.g. a proxy/servlet error page)
function isHtmlResponse(entry: RequestLogEntry | null): boolean {
  if (!entry) return false;
  const contentType = (entry.response_headers["content-type"] || "").toLowerCase();
  if (contentType.includes("text/html") || contentType.includes("application/xhtml")) return true;
  return /^\s*<(!doctype\s+html|html[\s>])/i.test(entry.response_body || "");
}

const responseJson = computed(() =>
  selected.value ? tryParseJson(selected.value.response_body) : undefined,
);
const requestJson = computed(() =>
  selected.value ? tryParseJson(selected.value.request_body) : undefined,
);

const isResponseHtml = computed(() => isHtmlResponse(selected.value));
// XML and HTML share the markup viewer / "xml" tab.
const isResponseXml = computed(() => isXmlResponse(selected.value) || isResponseHtml.value);

// Request body markup detection: by content-type header, falling back to a
// body sniff (an XML declaration / root element, or an HTML doctype).
const requestMarkupKind = computed<"xml" | "html" | null>(() => {
  const entry = selected.value;
  if (!entry?.request_body) return null;
  const headerKey = Object.keys(entry.request_headers).find(
    (k) => k.toLowerCase() === "content-type",
  );
  const contentType = (headerKey ? entry.request_headers[headerKey] : "").toLowerCase();
  if (contentType.includes("html")) return "html";
  if (contentType.includes("xml")) return "xml";
  if (contentType.includes("json") || requestJson.value !== undefined) return null;
  const body = entry.request_body;
  if (/^\s*<(!doctype\s+html|html[\s>])/i.test(body)) return "html";
  if (/^\s*<(\?xml\s|[A-Za-z_][\w:.-]*[\s>/])/.test(body)) return "xml";
  return null;
});

const settingsStore = useSettingsStore();
const storedLanguage = localStorage.getItem("inspector-snippet-language");
const snippetLanguage = ref<SnippetLanguage>(
  SNIPPET_LANGUAGES.find((l) => l.id === storedLanguage)?.id ?? "curl",
);
watch(snippetLanguage, (v) => localStorage.setItem("inspector-snippet-language", v));

const snippet = computed(() =>
  selected.value
    ? generateSnippet(snippetLanguage.value, selected.value, {
        attribution: settingsStore.settings.snippet_attribution,
      })
    : "",
);

// Auto-switch to XML tab when XML response is detected
watch(isResponseXml, (isXml) => {
  if (isXml && (bodyViewTab.value === "tree" || bodyViewTab.value === "flat")) {
    bodyViewTab.value = "xml";
  }
});

// FLAT view: detect if response is a FLAT composition (flat key-value object)
// or a structured COMPOSITION that could be flattened
const flatEntries = computed(() => {
  if (!responseJson.value || typeof responseJson.value !== "object") return null;
  const obj = responseJson.value as Record<string, unknown>;

  // Check if this looks like a FLAT composition (keys are path-like)
  const keys = Object.keys(obj);
  const looksFlat = keys.some(
    (k) => k.includes("/") && (k.includes("openEHR") || k.includes("ctx/")),
  );
  if (looksFlat) {
    return keys
      .filter((k) => {
        if (!flatFilter.value) return true;
        return k.toLowerCase().includes(flatFilter.value.toLowerCase());
      })
      .map((k) => ({ path: k, value: String(obj[k]) }));
  }

  // Check if it's a structured COMPOSITION
  if (obj._type === "COMPOSITION") {
    return null; // Would need Web Template to derive FLAT paths
  }

  return null;
});

const showFlatTab = computed(() => {
  if (!responseJson.value || typeof responseJson.value !== "object") return false;
  const obj = responseJson.value as Record<string, unknown>;
  const keys = Object.keys(obj);
  const looksFlat = keys.some(
    (k) => k.includes("/") && (k.includes("openEHR") || k.includes("ctx/")),
  );
  return looksFlat || obj._type === "COMPOSITION";
});

function responseBodySize(entry: RequestLogEntry): string {
  if (!entry.response_body) return "0 B";
  const bytes = new TextEncoder().encode(entry.response_body).length;
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function confirmClear() {
  showClearConfirm.value = true;
}

function doClear() {
  store.clear();
  void analytics.track("inspector_cleared");
  showClearConfirm.value = false;
}
</script>

<template>
  <div class="inspector-drawer" :style="{ height: drawerHeight }">
    <!-- Header bar -->
    <div class="inspector-header" data-tour="inspector-header">
      <button type="button" class="header-left row-action" @click="toggleDrawer">
        <span class="header-title">Request Inspector</span>
        <span v-if="store.entries.length > 0" class="entry-count-badge">
          {{ store.entries.length }}
        </span>
        <span v-if="store.hasErrors && drawerState === 'collapsed'" class="error-dot" />
        <kbd v-if="modifierHeld" class="shortcut-hint" aria-hidden="true">
          {{ inspectorShortcutLabel }}
        </kbd>
      </button>
      <div class="header-actions row-control">
        <button
          type="button"
          class="tour-trigger-btn"
          aria-label="Take a tour of the Request Inspector"
          data-tooltip="Take a tour of the Request Inspector"
          @click="replayTour"
        >
          <CompassIcon />
        </button>
        <button
          v-if="store.entries.length > 0"
          type="button"
          class="btn btn-sm clear-btn"
          data-tooltip="Clear request history"
          data-tooltip-desc="Remove all logged requests from the inspector (asks first)"
          data-tooltip-placement="top"
          @click="confirmClear"
        >
          <TrashIcon />
          Clear
        </button>
        <ConfirmDialog
          v-if="showClearConfirm"
          title="Clear request history?"
          confirm-label="Clear history"
          id-prefix="inspector-clear"
          @confirm="doClear"
          @cancel="showClearConfirm = false"
        >
          <p class="clear-text">
            This removes all {{ store.entries.length }} logged request{{
              store.entries.length === 1 ? "" : "s"
            }}
            from the inspector. It can't be undone.
          </p>
        </ConfirmDialog>
        <fieldset class="drawer-state-group">
          <legend class="sr-only">Panel height</legend>
          <button
            v-for="option in DRAWER_STATES"
            :key="option.state"
            type="button"
            class="state-btn"
            :class="{ active: drawerState === option.state }"
            :aria-label="option.label"
            :data-tooltip="option.label"
            :aria-pressed="drawerState === option.state"
            @click="setDrawerState(option.state)"
          >
            <DrawerStateIcon :state="option.state" />
          </button>
        </fieldset>
      </div>
    </div>

    <!-- Content (visible when not collapsed) -->
    <div v-if="drawerState !== 'collapsed'" class="inspector-content">
      <!-- Left: Log List -->
      <div class="log-pane" data-tour="inspector-log-list">
        <div class="log-filters">
          <input
            v-model="store.filterText"
            class="input filter-input"
            placeholder="Filter by URL..."
          />
        </div>
        <div ref="logListRef" class="log-list">
          <div
            v-for="entry in store.filteredEntries"
            :key="entry.id"
            class="log-entry"
            :class="{ selected: entry.id === store.selectedId }"
            @click="store.selectEntry(entry.id)"
          >
            <span :class="['method-badge', methodClass(entry.method)]">
              {{ entry.method }}
            </span>
            <span class="entry-path" :data-tooltip="entry.url">
              {{ extractPath(entry.url) }}
            </span>
            <span
              :class="['entry-status', entryStatusClass(entry)]"
              :data-tooltip="entry.error ?? entryStatusLabel(entry)"
            >
              {{ entryStatusLabel(entry) }}
            </span>
            <span class="entry-duration">{{
              entry.state === "pending" ? "…" : `${entry.duration_ms}ms`
            }}</span>
          </div>
          <div v-if="store.filteredEntries.length === 0" class="log-empty">
            {{ store.entries.length === 0 ? "No requests yet" : "No matches" }}
          </div>
        </div>
      </div>

      <!-- Right: Detail Panel -->
      <div class="detail-pane">
        <template v-if="selected">
          <!-- Tabs: Request / Response -->
          <div class="detail-tabs" data-tour="inspector-detail-tabs">
            <button
              :class="['tab-btn', { active: detailTab === 'request' }]"
              @click="detailTab = 'request'"
            >
              Request
            </button>
            <button
              :class="['tab-btn', { active: detailTab === 'response' }]"
              @click="detailTab = 'response'"
            >
              Response
            </button>
          </div>

          <div class="detail-body">
            <!-- REQUEST TAB -->
            <template v-if="detailTab === 'request'">
              <div class="detail-section">
                <div class="section-header">Summary</div>
                <div class="summary-grid">
                  <span class="summary-label">Method</span>
                  <span :class="['method-badge', methodClass(selected.method)]">{{
                    selected.method
                  }}</span>
                  <span class="summary-label">URL</span>
                  <span class="summary-value mono">{{ selected.url }}</span>
                  <span class="summary-label">Duration</span>
                  <span class="summary-value">{{
                    selected.state === "pending" ? "In progress…" : `${selected.duration_ms}ms`
                  }}</span>
                  <span class="summary-label">Time</span>
                  <span class="summary-value"
                    ><ReadableTime :value="formatTimestamp(selected.timestamp_ms)" seconds
                  /></span>
                </div>
              </div>

              <div class="detail-section">
                <div class="section-header">
                  Request Headers
                  <span class="header-count"
                    >({{ Object.keys(selected.request_headers).length }})</span
                  >
                </div>
                <table class="headers-table">
                  <tr v-for="(val, key) in selected.request_headers" :key="key">
                    <td class="header-key">{{ key }}</td>
                    <td class="header-value">
                      {{ val }}
                      <CopyButton :text="`${key}: ${val}`" title="Copy header" />
                    </td>
                  </tr>
                </table>
              </div>

              <div v-if="selected.request_body" class="detail-section">
                <div class="section-header">Request Body</div>
                <div v-if="requestMarkupKind" class="xml-container">
                  <XmlViewer :xml="selected.request_body" :html="requestMarkupKind === 'html'" />
                </div>
                <div v-if="!requestMarkupKind" class="body-view-tabs">
                  <button
                    :class="['tab-btn-sm', { active: bodyViewTab === 'tree' }]"
                    @click="bodyViewTab = 'tree'"
                  >
                    Tree
                  </button>
                  <button
                    :class="['tab-btn-sm', { active: bodyViewTab === 'raw' }]"
                    @click="bodyViewTab = 'raw'"
                  >
                    Raw
                  </button>
                </div>
                <div
                  v-if="!requestMarkupKind && bodyViewTab === 'tree' && requestJson !== undefined"
                  class="tree-container"
                >
                  <JsonTreeNode label="root" :value="requestJson" :depth="0" />
                </div>
                <div
                  v-else-if="
                    !requestMarkupKind && bodyViewTab === 'raw' && requestJson !== undefined
                  "
                  class="raw-container"
                >
                  <JsonViewer :value="requestJson" />
                </div>
                <pre v-else-if="!requestMarkupKind" class="raw-body">{{
                  selected.request_body
                }}</pre>
              </div>

              <div class="detail-section">
                <div class="section-header">Copy as code</div>
                <fieldset class="snippet-tabs">
                  <legend class="visually-hidden">Snippet language</legend>
                  <button
                    v-for="language in SNIPPET_LANGUAGES"
                    :key="language.id"
                    type="button"
                    :class="['tab-btn-sm', { active: snippetLanguage === language.id }]"
                    :aria-pressed="snippetLanguage === language.id"
                    @click="snippetLanguage = language.id"
                  >
                    {{ language.label }}
                  </button>
                </fieldset>
                <div class="curl-container">
                  <BashViewer
                    v-if="snippetLanguage === 'curl'"
                    :code="snippet"
                    copy-title="Copy snippet"
                    @copied="
                      analytics.track('inspector_snippet_copied', { language: snippetLanguage })
                    "
                  />
                  <CodeViewer
                    v-else
                    :code="snippet"
                    :language="snippetLanguage === 'fetch' ? 'javascript' : 'python'"
                    copy-title="Copy snippet"
                    @copied="
                      analytics.track('inspector_snippet_copied', { language: snippetLanguage })
                    "
                  />
                </div>
              </div>
            </template>

            <!-- RESPONSE TAB -->
            <template v-if="detailTab === 'response'">
              <div class="detail-section">
                <div class="section-header">Summary</div>
                <div class="summary-grid">
                  <span class="summary-label">Status</span>
                  <span :class="['summary-value', entryStatusClass(selected)]">
                    {{ entryStatusLabel(selected) }}
                  </span>
                  <template v-if="selected.error">
                    <span class="summary-label">Error</span>
                    <span class="summary-value mono status-5xx">{{ selected.error }}</span>
                  </template>
                  <span class="summary-label">Content-Type</span>
                  <span class="summary-value mono">{{
                    selected.response_headers["content-type"] || "N/A"
                  }}</span>
                  <span class="summary-label">Size</span>
                  <span class="summary-value">{{ responseBodySize(selected) }}</span>
                </div>
                <div v-if="selected.body_truncated" class="truncation-notice">
                  Response body truncated (exceeds 2 MB limit)
                </div>
              </div>

              <div class="detail-section">
                <div class="section-header">
                  Response Headers
                  <span class="header-count"
                    >({{ Object.keys(selected.response_headers).length }})</span
                  >
                </div>
                <table class="headers-table">
                  <tr v-for="(val, key) in selected.response_headers" :key="key">
                    <td class="header-key">{{ key }}</td>
                    <td class="header-value">
                      {{ val }}
                      <CopyButton :text="`${key}: ${val}`" title="Copy header" />
                    </td>
                  </tr>
                </table>
              </div>

              <div v-if="selected.response_body" class="detail-section">
                <div class="section-header">Response Body</div>
                <div class="body-view-tabs">
                  <button
                    v-if="!isResponseXml"
                    :class="['tab-btn-sm', { active: bodyViewTab === 'tree' }]"
                    @click="bodyViewTab = 'tree'"
                  >
                    Tree
                  </button>
                  <button
                    v-if="isResponseXml"
                    :class="['tab-btn-sm', { active: bodyViewTab === 'xml' }]"
                    @click="bodyViewTab = 'xml'"
                  >
                    {{ isResponseHtml ? "HTML" : "XML" }}
                  </button>
                  <button
                    :class="['tab-btn-sm', { active: bodyViewTab === 'raw' }]"
                    @click="bodyViewTab = 'raw'"
                  >
                    Raw
                  </button>
                  <button
                    v-if="showFlatTab"
                    :class="['tab-btn-sm', { active: bodyViewTab === 'flat' }]"
                    @click="bodyViewTab = 'flat'"
                  >
                    FLAT
                  </button>
                </div>

                <!-- Tree View -->
                <div
                  v-if="bodyViewTab === 'tree' && responseJson !== undefined"
                  class="tree-container"
                >
                  <div class="tree-toolbar">
                    <input
                      v-model="treeSearch"
                      class="input tree-search"
                      placeholder="Search tree..."
                    />
                  </div>
                  <div class="tree-scroll">
                    <JsonTreeNode
                      label="root"
                      :value="responseJson"
                      :depth="0"
                      :search-term="treeSearch"
                    />
                  </div>
                </div>

                <!-- XML View -->
                <div v-else-if="bodyViewTab === 'xml'" class="xml-container">
                  <XmlViewer :xml="selected.response_body || ''" :html="isResponseHtml" />
                </div>

                <!-- Raw View -->
                <div v-else-if="bodyViewTab === 'raw'" class="raw-container">
                  <JsonViewer v-if="responseJson !== undefined" :value="responseJson" />
                  <template v-else>
                    <div class="raw-toolbar">
                      <CopyButton
                        :text="selected.response_body || ''"
                        title="Copy response body"
                        size="md"
                        variant="bordered"
                      />
                    </div>
                    <pre class="raw-body">{{ selected.response_body }}</pre>
                  </template>
                </div>

                <!-- FLAT View -->
                <div v-else-if="bodyViewTab === 'flat'" class="flat-container">
                  <template v-if="flatEntries">
                    <input
                      v-model="flatFilter"
                      class="input flat-filter"
                      placeholder="Filter by path..."
                    />
                    <table class="flat-table">
                      <tr v-for="entry in flatEntries" :key="entry.path">
                        <td class="flat-path">
                          {{ entry.path }}
                          <CopyButton :text="entry.path" title="Copy path" />
                        </td>
                        <td class="flat-value">
                          {{ entry.value }}
                          <CopyButton :text="entry.value" title="Copy value" />
                        </td>
                      </tr>
                    </table>
                  </template>
                  <div v-else class="flat-notice">
                    FLAT view requires a composition in FLAT format. Load the template and use FLAT
                    Accept header to enable this view.
                  </div>
                </div>

                <!-- Fallback for non-JSON -->
                <pre v-else class="raw-body">{{ selected.response_body }}</pre>
              </div>
            </template>
          </div>
        </template>

        <div v-else class="detail-empty">Select a request to inspect</div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.inspector-drawer {
  border-top: 1px solid var(--color-border);
  background: var(--color-bg-secondary);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  transition: height 0.2s ease;
  flex-shrink: 0;
}

.shortcut-hint {
  padding: 1px 6px;
  border-radius: 4px;
  border: 1px solid var(--color-border);
  background: var(--color-bg-tertiary);
  color: var(--color-text);
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  line-height: 1.5;
}

.inspector-header {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 12px;
  height: 32px;
  min-height: 32px;
  background: var(--color-surface);
  border-bottom: 1px solid var(--color-border);
  cursor: pointer;
  user-select: none;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 8px;
}

.header-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--color-text-secondary);
}

.entry-count-badge {
  font-size: 10px;
  padding: 1px 6px;
  border-radius: 8px;
  background: var(--color-bg-tertiary);
  color: var(--color-text-secondary);
}

.error-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--color-error);
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 4px;
}

.clear-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.clear-text {
  margin: 0 0 12px;
}

/* Drawer height state buttons — collapsed / half / expanded, each a
   one-click jump to that height rather than a cycle, so the state you
   land on is always the one you clicked (see PRD-0005 for the three
   states themselves). */
.drawer-state-group {
  display: flex;
  gap: 2px;
  margin: 0 0 0 4px;
  padding: 0 0 0 6px;
  border: none;
  border-left: 1px solid var(--color-border);
}

/* Visually hidden but still readable by screen readers — the <fieldset>
   groups the three height-state buttons semantically (see the SonarCloud
   annotation on the earlier role="group" div), but a visible label would
   duplicate each button's own title/aria-pressed state. */
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.state-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 4px;
  background: none;
  color: var(--color-text-muted);
  cursor: pointer;
}

.state-btn:hover {
  color: var(--color-text-secondary);
  background: var(--color-surface-hover);
}

.state-btn.active {
  color: var(--color-primary);
  background: var(--color-bg-tertiary);
  border-color: var(--color-primary-dim);
}

.inspector-content {
  display: flex;
  flex: 1;
  overflow: hidden;
}

/* Log Pane */
.log-pane {
  width: 35%;
  min-width: 200px;
  border-right: 1px solid var(--color-border);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.log-filters {
  padding: 6px;
  border-bottom: 1px solid var(--color-border);
}

.filter-input {
  width: 100%;
  font-size: 11px;
  padding: 4px 8px;
}

.log-list {
  flex: 1;
  overflow-y: auto;
}

.log-entry {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 8px;
  cursor: pointer;
  font-size: 12px;
  border-bottom: 1px solid rgba(42, 58, 92, 0.3);
}

.log-entry:hover {
  background: var(--color-surface-hover);
}

.log-entry.selected {
  background: var(--color-bg-tertiary);
  border-left: 2px solid var(--color-primary);
}

.method-badge {
  font-size: 10px;
  font-weight: 700;
  padding: 1px 5px;
  border-radius: 3px;
  font-family: var(--font-mono);
  flex-shrink: 0;
  min-width: 42px;
  text-align: center;
}

.method-get {
  background: rgba(100, 149, 237, 0.15);
  color: #93baf8;
}
.method-post {
  background: rgba(107, 255, 142, 0.15);
  color: #6bff8e;
}
.method-put {
  background: rgba(255, 217, 61, 0.15);
  color: #ffd93d;
}
.method-delete {
  background: rgba(255, 107, 107, 0.15);
  color: #ff9595;
}
.method-other {
  background: var(--color-surface);
  color: var(--color-text-secondary);
}

.entry-path {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text-secondary);
  font-family: var(--font-mono);
  font-size: 11px;
}

.entry-status {
  font-family: var(--font-mono);
  font-weight: 600;
  font-size: 11px;
  flex-shrink: 0;
  white-space: nowrap;
}

.status-text {
  font-weight: 400;
}

.status-2xx {
  color: #6bff8e;
}
.status-3xx {
  color: #7aa7f5;
}
.status-4xx {
  color: #ffa500;
}
.status-5xx {
  color: #ff7b7b;
}
.status-pending {
  color: var(--color-text-secondary);
  font-style: italic;
}
.status-other {
  color: var(--color-text-muted);
}

.entry-duration {
  color: var(--color-text-muted);
  font-size: 10px;
  flex-shrink: 0;
  min-width: 40px;
  text-align: right;
}

.log-empty {
  padding: 24px;
  text-align: center;
  color: var(--color-text-muted);
  font-size: 12px;
}

/* Detail Pane */
.detail-pane {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.detail-tabs {
  display: flex;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-surface);
}

.tab-btn {
  padding: 6px 16px;
  border: none;
  background: none;
  color: var(--color-text-secondary);
  font-size: 12px;
  cursor: pointer;
  border-bottom: 2px solid transparent;
}

.tab-btn.active {
  color: var(--color-primary);
  border-bottom-color: var(--color-primary);
}

.tab-btn:hover {
  color: var(--color-text);
}

.detail-body {
  flex: 1;
  overflow-y: auto;
  padding: 8px 12px;
}

.detail-section {
  margin-bottom: 12px;
}

.section-header {
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  color: var(--color-text-muted);
  margin-bottom: 6px;
  letter-spacing: 0.5px;
}

.header-count {
  font-weight: 400;
  text-transform: none;
}

.summary-grid {
  display: grid;
  grid-template-columns: 80px 1fr;
  gap: 4px 8px;
  font-size: 12px;
}

.summary-label {
  color: var(--color-text-muted);
}

.summary-value {
  color: var(--color-text);
  word-break: break-all;
}

.mono {
  font-family: var(--font-mono);
  font-size: 11px;
}

.truncation-notice {
  margin-top: 6px;
  padding: 4px 8px;
  background: rgba(255, 217, 61, 0.1);
  color: var(--color-warning);
  border-radius: 4px;
  font-size: 11px;
}

/* Headers table */
.headers-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11px;
  font-family: var(--font-mono);
}

.headers-table tr {
  border-bottom: 1px solid rgba(42, 58, 92, 0.3);
}

.headers-table td {
  padding: 3px 6px;
  vertical-align: top;
}

.header-key {
  color: var(--color-primary);
  white-space: nowrap;
  width: 1%;
}

.header-value {
  color: var(--color-text);
  word-break: break-all;
}

/* Body view tabs */
.body-view-tabs {
  display: flex;
  gap: 2px;
  margin-bottom: 6px;
}

.tab-btn-sm {
  padding: 3px 10px;
  border: 1px solid var(--color-border);
  border-radius: 4px;
  background: none;
  color: var(--color-text-secondary);
  font-size: 11px;
  cursor: pointer;
}

.tab-btn-sm.active {
  background: var(--color-bg-tertiary);
  color: var(--color-primary);
  border-color: var(--color-primary-dim);
}

/* Tree view */
.tree-container {
  border: 1px solid var(--color-border);
  border-radius: 4px;
  background: var(--color-bg);
  overflow: hidden;
}

.tree-toolbar {
  padding: 4px 6px;
  border-bottom: 1px solid var(--color-border);
}

.tree-search {
  width: 100%;
  font-size: 11px;
  padding: 3px 6px;
}

.tree-scroll {
  max-height: 400px;
  overflow: auto;
  padding: 4px;
}

/* Raw view */
.raw-container {
  border: 1px solid var(--color-border);
  border-radius: 4px;
  background: var(--color-bg);
  max-height: 400px;
  overflow-y: auto;
}

.raw-toolbar {
  padding: 4px 6px;
  border-bottom: 1px solid var(--color-border);
  text-align: right;
}

.raw-body {
  padding: 8px;
  margin: 0;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-text);
  white-space: pre-wrap;
  word-break: break-all;
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  border-radius: 4px;
}

/* FLAT view */
.flat-container {
  border: 1px solid var(--color-border);
  border-radius: 4px;
  background: var(--color-bg);
  padding: 6px;
}

.flat-filter {
  width: 100%;
  font-size: 11px;
  padding: 3px 6px;
  margin-bottom: 6px;
}

.flat-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11px;
  font-family: var(--font-mono);
}

.flat-table tr {
  border-bottom: 1px solid rgba(42, 58, 92, 0.3);
}

.flat-table td {
  padding: 3px 6px;
  vertical-align: top;
}

.flat-path {
  color: var(--color-primary);
  word-break: break-all;
  max-width: 50%;
}

.flat-value {
  color: var(--color-text);
  word-break: break-all;
}

.flat-notice {
  padding: 16px;
  text-align: center;
  color: var(--color-text-muted);
  font-size: 12px;
}

.detail-empty {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: var(--color-text-muted);
  font-size: 13px;
}

/* XML view — bounded like .tree-container/.tree-scroll above, but the
   scrolling itself must happen on XmlViewer's own inner .xv-scroll (a flex
   column handing it the box's real height) rather than here: XmlViewer
   fills whatever height it's given instead of capping itself, so without
   this the box would just grow to the full (possibly huge) document height
   and defeat virtualization — see ADR-0023. */
.xml-container {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--color-border);
  border-radius: 4px;
  background: var(--color-bg);
  max-height: 400px;
  overflow: hidden;
}

/* Copy as code view */
.snippet-tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin: 0 0 6px;
  padding: 0;
  border: none;
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
.curl-container {
  border: 1px solid var(--color-border);
  border-radius: 4px;
  background: var(--color-bg);
  max-height: 400px;
  overflow-y: auto;
}
</style>
