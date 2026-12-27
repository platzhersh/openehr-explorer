<script setup lang="ts">
// A JsonViewer with its own panel search: the floating SearchButton or
// Ctrl/Cmd+F opens the SearchOverlay. Ctrl/Cmd+F is claimed only while this
// component is mounted, so mount it just for the visible view.
import { nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { useAnalytics } from "../composables/useAnalytics";
import JsonViewer from "./JsonViewer.vue";
import SearchButton from "./SearchButton.vue";
import SearchOverlay from "./SearchOverlay.vue";

const props = defineProps<{
  value: unknown;
  /** `view` reported with the `panel_search_used` analytics event. */
  analyticsView: string;
}>();

const analytics = useAnalytics();
const query = ref("");
const open = ref(false);
const matches = ref(0);
const current = ref(0);
const overlay = ref<InstanceType<typeof SearchOverlay> | null>(null);

function openSearch() {
  if (!open.value) {
    void analytics.track("panel_search_used", { view: props.analyticsView, tab: "json" });
  }
  open.value = true;
  current.value = 0;
  nextTick(() => overlay.value?.focus());
}

function closeSearch() {
  open.value = false;
  query.value = "";
  current.value = 0;
}

function step(delta: number) {
  if (matches.value === 0) return;
  current.value = (current.value + delta + matches.value) % matches.value;
}

watch(query, () => {
  current.value = 0;
});

function handleKeydown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key === "f") {
    e.preventDefault();
    openSearch();
  }
}

onMounted(() => window.addEventListener("keydown", handleKeydown));
onUnmounted(() => window.removeEventListener("keydown", handleKeydown));
</script>

<template>
  <SearchOverlay
    v-if="open"
    ref="overlay"
    v-model="query"
    placeholder="Search JSON..."
    :match-count="current"
    :total-matches="matches"
    @close="closeSearch"
    @next="step(1)"
    @previous="step(-1)"
  />
  <JsonViewer
    :value="value"
    :search-term="query"
    :current-match-index="current"
    @total-matches="matches = $event"
  >
    <template #actions>
      <SearchButton v-if="!open" @click="openSearch" />
    </template>
  </JsonViewer>
</template>
