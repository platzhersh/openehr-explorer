<script setup lang="ts">
import { ref, watch, computed, onMounted, onUnmounted, nextTick } from "vue";
import { useRoute, useRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { useServerStore } from "../stores/server";
import { useCompositionStore } from "../stores/composition";
import { useAnalytics } from "../composables/useAnalytics";
import type { PaletteCommand } from "../lib/commandPalette";
import { usePaletteCommands } from "../composables/usePaletteCommands";
import CompositionTree from "../components/CompositionTree.vue";
import FlatPathPanel from "../components/FlatPathPanel.vue";
import { aqlPathsForFlatPaths } from "../lib/aql/aqlPathIndex";
import { precedingVersionUid } from "../lib/versionUid";
import SearchOverlay from "../components/SearchOverlay.vue";
import TourReplayButton from "../components/TourReplayButton.vue";
import JsonViewer from "../components/JsonViewer.vue";
import CopyButton from "../components/CopyButton.vue";
import EditButton from "../components/EditButton.vue";
import DeleteButton from "../components/DeleteButton.vue";
import ArrowLeftIcon from "../components/ArrowLeftIcon.vue";
import PathsIcon from "../components/PathsIcon.vue";
import { useFocusTrap } from "../composables/useFocusTrap";
import CompositionStateBanner, {
  type CompositionState,
} from "../components/CompositionStateBanner.vue";
import ReadableTime from "../components/ReadableTime.vue";

const route = useRoute();
const router = useRouter();
const serverStore = useServerStore();
const compositionStore = useCompositionStore();
const analytics = useAnalytics();

const ehrId = computed(() => route.params.ehrId as string);
const compositionUid = computed(() => route.params.compositionUid as string);

const composition = ref<Record<string, unknown> | null>(null);
const flatComposition = ref<Record<string, unknown> | null>(null);
const webTemplate = ref<Record<string, unknown> | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const activeTab = ref<"pretty" | "json" | "flat" | "versions">("pretty");
const showFlatPaths = ref(false);
const highlightedPath = ref<string | null>(null);
const showDeleteDialog = ref(false);
const deleting = ref(false);

// Version history / CONTRIBUTION linkage (OEH-28)
interface CommitAudit {
  change_type: string | null;
  committer_name: string | null;
  time_committed: string | null;
  description: string | null;
}
interface CompositionVersion {
  version_id: string;
  preceding_version_uid: string | null;
  lifecycle_state: string | null;
  commit_audit: CommitAudit | null;
  time_committed: string | null;
}
const versions = ref<CompositionVersion[]>([]);
const versionsLoading = ref(false);
const versionsError = ref<string | null>(null);
const contributionLookupError = ref<string | null>(null);

// The versioned_object_uid is the part of a version UID before the first
// "::" (e.g. `abc123::system.example.com::1` -> `abc123`).
const versionedObjectUid = computed(() => compositionUid.value.split("::")[0]);

// Deleted / superseded state, where the server can report it (Better Platform).
const compositionState = ref<CompositionState | null>(null);
const restoring = ref(false);
const restoreError = ref<string | null>(null);
const isBetter = computed(() => serverStore.activeServer?.server_type === "better_platform");
let stateRequestId = 0;

async function loadCompositionState() {
  const requestId = ++stateRequestId;
  const serverId = serverStore.activeServerId;
  const uid = compositionUid.value;
  if (!isBetter.value || !serverId || !uid) return;
  try {
    const state = await invoke<CompositionState | null>("get_composition_state", {
      serverId,
      compositionUid: uid,
    });
    if (requestId === stateRequestId) compositionState.value = state;
  } catch (e) {
    // Only an extra hint: the viewer works without it.
    console.warn("Could not read the composition state:", e);
  }
}

watch(
  [() => serverStore.activeServerId, compositionUid, isBetter],
  () => {
    compositionState.value = null;
    restoreError.value = null;
    restoring.value = false;
    void loadCompositionState();
  },
  { immediate: true },
);

function openVersion(uid: string) {
  router.replace({ name: "composition", params: { ehrId: ehrId.value, compositionUid: uid } });
}

async function handleRestore() {
  const serverId = serverStore.activeServerId;
  const state = compositionState.value;
  if (!serverId || !state) return;
  const requestId = stateRequestId;
  restoring.value = true;
  restoreError.value = null;
  try {
    const newUid = await invoke<string>("restore_composition", {
      serverId,
      compositionUid: state.latest_uid,
    });
    void analytics.track("composition_restored", { outcome: "success" });
    // The user may have moved on while the server worked.
    if (requestId === stateRequestId) openVersion(newUid);
  } catch (e) {
    void analytics.track("composition_restored", { outcome: "error" });
    if (requestId === stateRequestId) restoreError.value = String(e);
  } finally {
    if (requestId === stateRequestId) restoring.value = false;
  }
}

// The newest version listed for the composition on screen. Filled by the
// Versions tab and kept while moving between that composition's versions.
const latestListed = ref<string | null>(null);
watch([() => serverStore.activeServerId, versionedObjectUid], () => {
  latestListed.value = null;
});

// `uid::system::3` -> 3. A bare uid names no particular version.
function versionNumber(versionUid: string): number {
  return Number.parseInt(versionUid.split("::")[2] ?? "", 10);
}

// The version displayed, which a bare route uid does not name.
const shownVersionUid = computed(() =>
  precedingVersionUid(compositionUid.value, composition.value),
);

// What the banner reports: the server's own answer (Better), else "an older
// version" when the version on screen precedes the newest one listed.
const shownState = computed<CompositionState | null>(() => {
  if (compositionState.value) return compositionState.value;
  const latest = latestListed.value;
  if (!latest) return null;
  // False too when the uid on screen names no version.
  const isOlder = versionNumber(shownVersionUid.value) < versionNumber(latest);
  if (!isOlder) return null;
  return { deleted: false, is_latest: false, latest_uid: latest };
});

// Only the latest version of an existing composition can be edited or deleted.
const canWrite = computed(
  () => !shownState.value?.deleted && shownState.value?.is_latest !== false,
);

function isOnScreen(versionUid: string): boolean {
  return versionUid === shownVersionUid.value;
}

function viewVersion(versionUid: string) {
  activeTab.value = "pretty";
  openVersion(versionUid);
  void analytics.track("composition_version_viewed", { mode: "open" });
}

// Search state
const showPanelSearch = ref(false);
const panelSearchQuery = ref("");
const currentMatchIndex = ref(0);
const searchOverlayRef = ref<InstanceType<typeof SearchOverlay> | null>(null);

watch(
  [() => serverStore.activeServerId, compositionUid],
  async ([serverId, uid]) => {
    if (!serverId || !uid) return;
    loading.value = true;
    error.value = null;
    // Track the initial composition open with the default format — subsequent
    // tab changes are tracked in the `watch(activeTab)` handler below.
    void analytics.track("composition_viewed", { format: activeTab.value });
    try {
      composition.value = await invoke("get_composition", {
        serverId,
        ehrId: ehrId.value,
        compositionUid: uid,
      });

      // Try to fetch FLAT format
      try {
        flatComposition.value = await invoke("get_composition_flat", {
          serverId,
          ehrId: ehrId.value,
          compositionUid: uid,
        });
      } catch {
        flatComposition.value = null;
      }

      // Try to fetch web template for pretty view
      const templateId =
        (composition.value as any)?.archetype_details?.template_id?.value ??
        (composition.value as any)?.archetype_node_id;
      if (templateId) {
        try {
          webTemplate.value = await invoke("get_web_template", {
            serverId,
            templateId,
          });
        } catch {
          webTemplate.value = null;
        }
      }
    } catch (e) {
      error.value = String(e);
    } finally {
      loading.value = false;
    }
  },
  { immediate: true },
);

// Search functionality
function handleKeydown(e: KeyboardEvent) {
  // The delete dialog traps focus; opening the search behind it would pull focus out.
  if (!composition.value || showDeleteDialog.value) return;

  if ((e.ctrlKey || e.metaKey) && e.key === "f") {
    e.preventDefault();
    if (!showPanelSearch.value)
      void analytics.track("panel_search_used", { view: "composition", tab: activeTab.value });
    showPanelSearch.value = true;
    currentMatchIndex.value = 0;
    nextTick(() => searchOverlayRef.value?.focus());
  }
}

function closePanelSearch() {
  showPanelSearch.value = false;
  panelSearchQuery.value = "";
  currentMatchIndex.value = 0;
}

// Clear search when switching tabs or compositions
watch(activeTab, (tab) => {
  closePanelSearch();
  // Track which composition-view format the user prefers. `format` is a
  // known-enum string, not free text — safe to send.
  void analytics.track("composition_viewed", { format: tab });
});

watch(compositionUid, () => {
  closePanelSearch();
  // Version history is scoped to the composition being viewed — drop any
  // stale data from the previous one so switching compositions doesn't
  // briefly show the wrong history.
  versions.value = [];
  versionsError.value = null;
  contributionLookupError.value = null;
});

// Lazily fetch version history the first time the Versions tab is opened.
watch(activeTab, async (tab) => {
  if (tab !== "versions" || !serverStore.activeServerId || versions.value.length > 0) return;
  versionsLoading.value = true;
  versionsError.value = null;
  const serverId = serverStore.activeServerId;
  const objectUid = versionedObjectUid.value;
  // A reply can arrive after the viewer has moved to another composition.
  const isStale = () =>
    serverId !== serverStore.activeServerId || objectUid !== versionedObjectUid.value;
  try {
    const listed = await invoke<CompositionVersion[]>("get_composition_versions", {
      serverId,
      ehrId: ehrId.value,
      versionedObjectUid: objectUid,
    });
    if (isStale()) return;
    versions.value = listed;
    latestListed.value = listed.reduce<string | null>(
      (latest, v) =>
        !latest || versionNumber(v.version_id) > versionNumber(latest) ? v.version_id : latest,
      null,
    );
    void analytics.track("composition_version_viewed", { mode: "list" });
  } catch (e) {
    if (!isStale()) versionsError.value = String(e);
  } finally {
    versionsLoading.value = false;
  }
});

// Resolve the CONTRIBUTION a given version was committed as part of, then
// navigate to the Contribution viewer (OEH-28).
async function viewContribution(versionId: string) {
  if (!serverStore.activeServerId) return;
  contributionLookupError.value = null;
  try {
    const contributionUid = await invoke<string | null>("get_composition_version_contribution", {
      serverId: serverStore.activeServerId,
      ehrId: ehrId.value,
      versionedObjectUid: versionedObjectUid.value,
      versionUid: versionId,
    });
    if (!contributionUid) {
      contributionLookupError.value =
        "This server did not report a contribution reference for this version.";
      return;
    }
    router.push({
      name: "contribution",
      params: { ehrId: ehrId.value, contributionUid },
      state: { contributionSource: "composition_version" },
    });
  } catch (e) {
    contributionLookupError.value = String(e);
  }
}

function goBack() {
  router.push({ name: "ehr-detail", params: { ehrId: ehrId.value } });
}

// Data shown in the JSON / FLAT tabs — JsonViewer takes the parsed value
// directly rather than a pre-stringified, pre-highlighted string.
const jsonViewerData = computed(() => {
  return activeTab.value === "flat" && flatComposition.value
    ? flatComposition.value
    : composition.value;
});

// Text for the header's "copy active tab" button — works regardless of
// which tab is showing (unlike JsonViewer's own copy button, which only
// exists once the JSON/FLAT tab is mounted).
const headerCopyText = computed(() => JSON.stringify(jsonViewerData.value, null, 2));

// Match count comes from JsonViewer itself (see @total-matches below); this
// just tracks the total so the SearchOverlay can show "X of Y" and so
// next/previous navigation knows how far to wrap.
const jsonMatches = ref(0);

function goToNextMatch() {
  if (jsonMatches.value === 0) return;
  currentMatchIndex.value = (currentMatchIndex.value + 1) % jsonMatches.value;
}

function goToPreviousMatch() {
  if (jsonMatches.value === 0) return;
  currentMatchIndex.value = (currentMatchIndex.value - 1 + jsonMatches.value) % jsonMatches.value;
}

// Reset to the first match whenever the search query changes — JsonViewer
// scrolls the (new) current match into view on its own.
watch(panelSearchQuery, () => {
  currentMatchIndex.value = 0;
});

// Extract flat paths from the flat composition or web template
const flatPaths = computed(() => {
  if (flatComposition.value && typeof flatComposition.value === "object") {
    return Object.keys(flatComposition.value).sort();
  }
  return [];
});

const flatAqlPaths = computed(() =>
  webTemplate.value ? aqlPathsForFlatPaths(webTemplate.value, flatPaths.value) : {},
);

function handleEdit() {
  router.push({
    name: "edit-composition",
    params: { ehrId: ehrId.value, compositionUid: compositionUid.value },
  });
}

async function handleDelete() {
  if (!serverStore.activeServerId) return;

  deleting.value = true;
  let deleteSucceeded = false;
  try {
    await compositionStore.deleteComposition(
      serverStore.activeServerId,
      ehrId.value,
      precedingVersionUid(compositionUid.value, composition.value),
    );
    deleteSucceeded = true;
    showDeleteDialog.value = false;
    void analytics.track("composition_deleted", { outcome: "success" });
    // Where a delete can be undone, stay here and offer that. Deleted
    // compositions aren't listed, so this page is the way back to them.
    await loadCompositionState();
    if (compositionState.value?.deleted) {
      versions.value = [];
      return;
    }
    // Navigate back to EHR detail
    router.push({ name: "ehr-detail", params: { ehrId: ehrId.value } });
  } catch (e) {
    // Failures after the delete itself (reloading state) are not delete errors.
    if (!deleteSucceeded) void analytics.track("composition_deleted", { outcome: "error" });
    error.value = `Failed to delete composition: ${e}`;
  } finally {
    deleting.value = false;
  }
}

// Keyboard event listeners
onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
});

onUnmounted(() => {
  window.removeEventListener("keydown", handleKeydown);
});

// Ctrl/Cmd+K quick actions that only apply while a composition is open.
usePaletteCommands(() => {
  const tabs = [
    { id: "pretty", label: "Pretty", keywords: ["tree", "readable"] },
    { id: "json", label: "JSON", keywords: ["structured", "raw"] },
    { id: "flat", label: "FLAT", keywords: ["paths", "key value"] },
    { id: "versions", label: "Versions", keywords: ["history", "audit"] },
  ] as const;
  // The FLAT tab is disabled when its data failed to load; mirror that here.
  const available = tabs.filter((tab) => tab.id !== "flat" || flatComposition.value);
  const commands: PaletteCommand[] = available.map((tab) => ({
    id: `composition:tab-${tab.id}`,
    label: `Composition: Show ${tab.label} view`,
    keywords: ["view", "tab", "composition", ...tab.keywords],
    run: () => {
      activeTab.value = tab.id;
    },
  }));
  commands.push({
    id: "composition:paths",
    label: `Composition: ${showFlatPaths.value ? "Hide" : "Show"} paths`,
    keywords: ["flat", "aql", "path", "composition"],
    run: () => {
      showFlatPaths.value = !showFlatPaths.value;
    },
  });
  if (canWrite.value) {
    commands.push(
      {
        id: "composition:edit",
        label: "Composition: Edit",
        keywords: ["modify", "update", "composition"],
        run: handleEdit,
      },
      {
        id: "composition:delete",
        label: "Composition: Delete",
        keywords: ["remove", "composition"],
        // Opens the same confirmation dialog as the Delete button.
        run: () => {
          showDeleteDialog.value = true;
        },
      },
    );
  }
  return commands;
});
const dialogOverlayEl = ref<HTMLElement | null>(null);
useFocusTrap(dialogOverlayEl);
</script>

<template>
  <div class="composition-viewer">
    <div class="viewer-header">
      <button class="btn btn-sm" @click="goBack">
        <ArrowLeftIcon />
        Back
      </button>
      <h2>Composition</h2>
      <div class="header-actions">
        <TourReplayButton tour-id="composition" view-label="Composition Viewer" />
        <div class="tab-bar" data-tour="composition-tabs">
          <button
            class="tab"
            :class="{ active: activeTab === 'pretty' }"
            @click="activeTab = 'pretty'"
          >
            Pretty
          </button>
          <button class="tab" :class="{ active: activeTab === 'json' }" @click="activeTab = 'json'">
            JSON
          </button>
          <button
            class="tab"
            :class="{ active: activeTab === 'flat' }"
            @click="activeTab = 'flat'"
            :disabled="!flatComposition"
          >
            FLAT
          </button>
          <button
            type="button"
            class="tab"
            :class="{ active: activeTab === 'versions' }"
            @click="activeTab = 'versions'"
          >
            Versions
          </button>
        </div>
        <button
          type="button"
          class="btn btn-sm"
          data-tour="composition-paths"
          @click="showFlatPaths = !showFlatPaths"
        >
          <PathsIcon />
          {{ showFlatPaths ? "Hide" : "Show" }} Paths
        </button>
        <CopyButton
          :text="headerCopyText"
          title="Copy JSON to clipboard"
          size="md"
          variant="bordered"
          data-tour="composition-copy"
        />
        <EditButton
          v-if="canWrite"
          title="Edit composition"
          variant="bordered"
          size="md"
          @click="handleEdit"
        />
        <DeleteButton
          v-if="canWrite"
          title="Delete composition"
          variant="bordered"
          size="md"
          @click="showDeleteDialog = true"
        />
      </div>
    </div>

    <CompositionStateBanner
      v-if="shownState"
      :state="shownState"
      :restoring="restoring"
      :error="restoreError"
      @restore="handleRestore"
      @view-latest="openVersion(shownState.latest_uid)"
    />

    <div v-if="loading" class="loading">Loading composition...</div>
    <div v-else-if="error" class="error-msg">{{ error }}</div>
    <div v-else-if="composition" class="viewer-content">
      <div
        class="main-content"
        :class="{
          'with-sidebar': showFlatPaths,
          'main-content--bounded': activeTab === 'json' || activeTab === 'flat',
        }"
      >
        <!-- Pretty View -->
        <div v-if="activeTab === 'pretty'" class="pretty-view">
          <SearchOverlay
            v-if="showPanelSearch"
            ref="searchOverlayRef"
            v-model="panelSearchQuery"
            placeholder="Search composition tree..."
            @close="closePanelSearch"
            @next="goToNextMatch"
            @previous="goToPreviousMatch"
          />
          <CompositionTree
            :data="composition"
            :web-template="webTemplate"
            :highlighted-path="highlightedPath"
            :search-query="panelSearchQuery"
            :server-id="serverStore.activeServerId"
          />
        </div>

        <!-- JSON View -->
        <div v-if="activeTab === 'json'" class="json-view">
          <SearchOverlay
            v-if="showPanelSearch"
            ref="searchOverlayRef"
            v-model="panelSearchQuery"
            placeholder="Search JSON..."
            :match-count="currentMatchIndex"
            :total-matches="jsonMatches"
            @close="closePanelSearch"
            @next="goToNextMatch"
            @previous="goToPreviousMatch"
          />
          <JsonViewer
            :value="jsonViewerData"
            :search-term="panelSearchQuery"
            :current-match-index="currentMatchIndex"
            @total-matches="jsonMatches = $event"
          />
        </div>

        <!-- FLAT View -->
        <div v-if="activeTab === 'flat'" class="json-view">
          <SearchOverlay
            v-if="showPanelSearch"
            ref="searchOverlayRef"
            v-model="panelSearchQuery"
            placeholder="Search FLAT..."
            :match-count="currentMatchIndex"
            :total-matches="jsonMatches"
            @close="closePanelSearch"
            @next="goToNextMatch"
            @previous="goToPreviousMatch"
          />
          <JsonViewer
            :value="jsonViewerData"
            :search-term="panelSearchQuery"
            :current-match-index="currentMatchIndex"
            @total-matches="jsonMatches = $event"
          />
        </div>

        <!-- Versions View (OEH-28) -->
        <div v-if="activeTab === 'versions'" class="versions-view">
          <div v-if="versionsLoading" class="loading">Loading version history...</div>
          <div v-else-if="versionsError" class="error-msg">{{ versionsError }}</div>
          <div v-else-if="versions.length === 0" class="empty-versions">
            No version history available for this composition.
          </div>
          <template v-else>
            <div v-if="contributionLookupError" class="contribution-lookup-error">
              {{ contributionLookupError }}
            </div>
            <div v-for="v in versions" :key="v.version_id" class="version-row">
              <div class="version-row-main">
                <div class="version-row-id mono">{{ v.version_id }}</div>
                <div class="version-row-meta">
                  <span v-if="v.commit_audit?.change_type" class="badge">{{
                    v.commit_audit.change_type
                  }}</span>
                  <span v-if="v.commit_audit?.committer_name">{{
                    v.commit_audit.committer_name
                  }}</span>
                  <ReadableTime v-if="v.time_committed" :value="v.time_committed" />
                </div>
                <div v-if="v.commit_audit?.description" class="version-row-description">
                  {{ v.commit_audit.description }}
                </div>
              </div>
              <div class="version-row-actions">
                <button
                  type="button"
                  class="btn btn-sm"
                  :disabled="isOnScreen(v.version_id)"
                  data-tooltip="Show this version in the Pretty, JSON and FLAT views"
                  @click="viewVersion(v.version_id)"
                >
                  {{ isOnScreen(v.version_id) ? "Viewing" : "View version" }}
                </button>
                <button type="button" class="btn btn-sm" @click="viewContribution(v.version_id)">
                  View Contribution
                </button>
              </div>
            </div>
          </template>
        </div>
      </div>

      <!-- FLAT Path Panel -->
      <FlatPathPanel
        v-if="showFlatPaths"
        :paths="flatPaths"
        :aql-paths="flatAqlPaths"
        @highlight="highlightedPath = $event"
      />
    </div>

    <!-- Delete Confirmation Dialog -->
    <div
      v-if="showDeleteDialog"
      ref="dialogOverlayEl"
      class="dialog-overlay"
      @click.self="showDeleteDialog = false"
      @keydown.esc.prevent="showDeleteDialog = false"
    >
      <div
        class="dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="delete-composition-title"
      >
        <h3 id="delete-composition-title">Delete Composition</h3>
        <p>
          Are you sure you want to delete this composition?
          {{
            isBetter
              ? "You can restore it from this page afterwards."
              : "This action cannot be undone."
          }}
        </p>
        <div class="dialog-actions">
          <button
            type="button"
            class="btn btn-sm"
            data-autofocus
            @click="showDeleteDialog = false"
            :disabled="deleting"
          >
            Cancel
          </button>
          <button class="btn btn-sm btn-danger" @click="handleDelete" :disabled="deleting">
            {{ deleting ? "Deleting..." : "Delete" }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.composition-viewer {
  height: 100%;
  display: flex;
  flex-direction: column;
}

.viewer-header {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 16px;
  padding: 12px 24px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-bg);
  position: sticky;
  top: 0;
  z-index: 1;
}
.viewer-header h2 {
  font-size: 16px;
  font-weight: 600;
}
.header-actions {
  margin-left: auto;
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  align-items: center;
  gap: 8px;
}

.tab-bar {
  display: flex;
  flex-wrap: wrap;
  gap: 1px;
  background: var(--color-border);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  overflow: hidden;
}
.tab {
  flex: 1 0 auto;
  white-space: nowrap;
  padding: 4px 12px;
  background: var(--color-surface);
  color: var(--color-text-secondary);
  border: none;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s;
}
.tab.active {
  background: var(--color-primary-dim);
  color: #fff;
}
.tab:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.viewer-content {
  flex: 1;
  display: flex;
  overflow: hidden;
}

.main-content {
  flex: 1;
  overflow-y: auto;
  padding: 16px 24px;
}
.main-content.with-sidebar {
  border-right: 1px solid var(--color-border);
}

/* The JSON and FLAT tabs need a real bounded height to virtualize against
   (JsonViewer.vue fills whatever height it's given rather than guessing a
   viewport-relative max-height — see ADR-0023) — so while either is
   active, main-content itself stops scrolling and instead becomes a flex
   column that hands `.json-view` the remaining space below the tab bar.
   The Pretty/Versions tabs are untouched and keep scrolling normally. */
.main-content.main-content--bounded {
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.json-view {
  overflow: auto;
}
.main-content--bounded .json-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.versions-view {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.empty-versions {
  padding: 16px 0;
  color: var(--color-text-muted);
  font-size: 13px;
}
.contribution-lookup-error {
  padding: 8px 12px;
  background: rgba(255, 90, 90, 0.1);
  border: 1px solid rgba(255, 90, 90, 0.3);
  border-radius: var(--radius);
  color: var(--color-error);
  font-size: 12px;
}
.version-row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  background: var(--color-surface);
}
.version-row-actions {
  display: flex;
  gap: 8px;
}
.version-row-main {
  min-width: 0;
  flex: 1;
}
.version-row-id {
  font-size: 12px;
  word-break: break-all;
}
.version-row-meta {
  display: flex;
  gap: 10px;
  align-items: center;
  margin-top: 4px;
  font-size: 12px;
  color: var(--color-text-secondary);
}
.version-row-description {
  margin-top: 4px;
  font-size: 12px;
  color: var(--color-text-muted);
}
.badge {
  display: inline-block;
  padding: 2px 8px;
  border-radius: var(--radius);
  background: var(--color-primary-dim);
  color: #fff;
  font-size: 11px;
  font-weight: 600;
}

.dialog-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.5);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.dialog {
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  padding: 24px;
  min-width: 400px;
  max-width: 500px;
}

.dialog h3 {
  margin: 0 0 16px 0;
  font-size: 18px;
  font-weight: 600;
}

.dialog p {
  margin: 0 0 24px 0;
  color: var(--color-text-secondary);
  line-height: 1.5;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 12px;
}

.btn-danger {
  background: rgba(255, 90, 90, 0.1);
  color: var(--color-error);
  border: 1px solid rgba(255, 90, 90, 0.3);
}

.btn-danger:hover:not(:disabled) {
  background: rgba(255, 90, 90, 0.2);
}
</style>
