import { computed, ref, watch, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { ServerProfile } from "../stores/server";

/**
 * Template tags, which only Better Platform has (ADR-0030): a server-side
 * filter for the template list and the selected template's tags.
 */
export function useTemplateTags(
  server: Ref<ServerProfile | null | undefined>,
  templateId: Ref<string | undefined>,
) {
  const supported = computed(() => server.value?.server_type === "better_platform");

  /** IDs matching the applied filter; `null` while no filter is applied. */
  const matchingIds = ref<Set<string> | null>(null);
  const filtering = ref(false);
  const filterError = ref<string | null>(null);
  // Bumped to drop replies that no longer belong to what's on screen.
  let filterRun = 0;

  function clearFilter() {
    filterRun++;
    matchingIds.value = null;
    filtering.value = false;
    filterError.value = null;
  }

  async function applyFilter(criteria: string[]) {
    if (!server.value) return;
    const run = ++filterRun;
    filtering.value = true;
    filterError.value = null;
    try {
      const ids = await invoke<string[]>("list_template_ids_by_tags", {
        serverId: server.value.id,
        tags: criteria,
      });
      if (run === filterRun) matchingIds.value = new Set(ids);
    } catch (e) {
      if (run === filterRun) {
        // Don't leave an earlier filter's results under the new criteria.
        matchingIds.value = null;
        filterError.value = String(e);
      }
    } finally {
      if (run === filterRun) filtering.value = false;
    }
  }

  watch(() => server.value?.id, clearFilter);

  const tags = ref<Record<string, string[]>>({});
  let tagsRun = 0;

  watch(
    [() => server.value?.id, templateId, supported],
    async ([serverId, id]) => {
      const run = ++tagsRun;
      tags.value = {};
      if (!supported.value || !serverId || !id) return;
      try {
        const result = await invoke<Record<string, string[]>>("get_template_tags", {
          serverId,
          templateId: id,
        });
        if (run === tagsRun) tags.value = result;
      } catch (e) {
        // Extra information only: the template view works without it.
        console.warn("Could not read template tags:", e);
      }
    },
    { immediate: true },
  );

  return { supported, matchingIds, filtering, filterError, applyFilter, clearFilter, tags };
}
