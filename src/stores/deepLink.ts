import { defineStore } from "pinia";
import { ref } from "vue";
import {
  parseCollection,
  parseDeepLink,
  resolveCollectionUrl,
  trimTrailingSlashes,
  MAX_COLLECTION_BYTES,
  type Collection,
  type DeepLinkAction,
} from "../lib/deepLink";
import { normalizeSource } from "../lib/attribution";
import { useAnalytics } from "../composables/useAnalytics";
import { useSettingsStore } from "./settings";
import { useQueryStore, type SavedQuery } from "./query";
import { useServerStore } from "./server";

/** What the confirmation dialog shows; a collection is downloaded before asking. */
export interface PendingDeepLink {
  action: DeepLinkAction;
  collection?: Collection;
}

export interface DeepLinkOutcome {
  route: "/aql" | "/servers";
  /** Shown after navigating, e.g. what was imported. */
  message?: string;
}

async function fetchCollection(url: string): Promise<Collection> {
  const target = resolveCollectionUrl(url);
  if (!target) throw new Error("This collection URL is not supported.");
  const response = await fetch(target, { redirect: "follow", credentials: "omit" });
  if (!response.ok) throw new Error(`Could not download the collection (HTTP ${response.status}).`);
  const text = await response.text();
  if (text.length > MAX_COLLECTION_BYTES) throw new Error("The collection is too large.");
  const collection = parseCollection(text);
  if (!collection) {
    throw new Error("The file is not a valid openehr-explorer.json collection.");
  }
  return collection;
}

export const useDeepLinkStore = defineStore("deepLink", () => {
  const pending = ref<PendingDeepLink | null>(null);
  const error = ref<string | null>(null);
  // Bumped per incoming link so a slow collection download can't overwrite a newer link.
  let receiveSeq = 0;

  // A link that launches the app on its very first run arrives before the
  // consent question is answered; hold its count until then (OEH-178).
  const deferredOpens: { action: string; src: string }[] = [];

  /** Consent-gated; counts the open, never the query, server or collection. */
  function trackOpen(props: { action: string; src: string }) {
    if (!useSettingsStore().settings.analytics_consent_asked) {
      deferredOpens.push(props);
      return;
    }
    void useAnalytics().track("deep_link_opened", props);
  }

  function flushDeferredAnalytics() {
    for (const props of deferredOpens.splice(0)) {
      void useAnalytics().track("deep_link_opened", props);
    }
  }

  /** Parse an incoming link and, if valid, queue it for confirmation. Never applies anything. */
  async function receive(raw: string): Promise<void> {
    const seq = ++receiveSeq;
    error.value = null;
    const parsed = parseDeepLink(raw);
    if (!parsed.ok) {
      error.value = parsed.error;
      pending.value = null;
      return;
    }
    trackOpen({ action: parsed.action.kind, src: normalizeSource(parsed.action.src) });
    try {
      const next: PendingDeepLink =
        parsed.action.kind === "open-collection"
          ? { action: parsed.action, collection: await fetchCollection(parsed.action.url) }
          : { action: parsed.action };
      if (seq === receiveSeq) pending.value = next;
    } catch (e) {
      if (seq !== receiveSeq) return;
      pending.value = null;
      error.value = e instanceof Error ? e.message : String(e);
    }
  }

  function dismiss() {
    receiveSeq++;
    pending.value = null;
    error.value = null;
  }

  /** Apply the confirmed link and say where to go next. */
  async function apply(): Promise<DeepLinkOutcome | null> {
    const current = pending.value;
    if (!current) return null;
    // Stays pending if applying throws, so the dialog can show the failure and retry.
    const outcome = await applyAction(current);
    if (pending.value === current) pending.value = null;
    return outcome;
  }

  async function applyAction(current: PendingDeepLink): Promise<DeepLinkOutcome | null> {
    const { action } = current;

    if (action.kind === "open-query") {
      useQueryStore().queryText = action.aql;
      return { route: "/aql" };
    }

    const serverStore = useServerStore();
    if (action.kind === "add-server") {
      const existing = serverStore.profiles.find(
        (p) => trimTrailingSlashes(p.base_url) === action.baseUrl,
      );
      if (existing) {
        serverStore.setActiveServer(existing.id);
        return { route: "/servers", message: `"${existing.name}" is already set up; selected it.` };
      }
      const id = crypto.randomUUID();
      await serverStore.saveProfile({
        id,
        name: action.name,
        base_url: action.baseUrl,
        server_type: action.serverType,
        // Links never carry credentials; the user adds them after the import.
        auth_method: { type: "none" },
        api_path_prefix: action.apiPathPrefix,
      });
      serverStore.setActiveServer(id);
      return {
        route: "/servers",
        message: `Added "${action.name}". Add credentials by editing the profile if it needs any.`,
      };
    }

    const collection = current.collection;
    if (!collection) return null;
    const queryStore = useQueryStore();
    await queryStore.loadSavedQueries();
    const known = new Set(queryStore.savedQueries.map((q) => `${q.name}\n${q.query}`));
    let added = 0;
    for (const item of collection.queries) {
      if (known.has(`${item.name}\n${item.query}`)) continue;
      const saved: SavedQuery = {
        id: crypto.randomUUID(),
        name: item.name,
        query: item.query,
        server_id: null,
        created_at: new Date().toISOString(),
      };
      await queryStore.saveQuery(saved);
      added++;
    }
    return { route: "/aql", message: `Imported ${added} of ${collection.queries.length} queries.` };
  }

  return { pending, error, receive, dismiss, apply, flushDeferredAnalytics };
});
