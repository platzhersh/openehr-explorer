// What happens once a sandbox preset profile is saved (OEH-175).

import { starterQueries, type SandboxPresetId } from "../lib/sandboxPresets";

/** Where a preset was picked: a deep link, the Add Server menu, or the empty-state card. */
export type SandboxVia = "link" | "menu" | "welcome";
import { useQueryStore } from "../stores/query";
import { useAnalytics } from "./useAnalytics";

export function useSandboxStarter() {
  const queryStore = useQueryStore();
  const analytics = useAnalytics();

  /** Add the starter queries. A failure here must not undo the new profile. */
  async function seedSandbox(serverId: string, preset: SandboxPresetId, via: SandboxVia) {
    void analytics.track("sandbox_preset_used", { preset, via });
    try {
      for (const query of starterQueries(serverId, new Date().toISOString())) {
        await queryStore.saveQuery(query);
      }
    } catch (e) {
      console.error("Could not save starter queries:", e);
    }
  }

  return { seedSandbox };
}
