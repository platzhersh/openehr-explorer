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
import { useQueryStore, type SavedQuery } from "./query";
import { useServerStore } from "./server";

/** What the confirmation dialog shows. Nothing is fetched before the user confirms. */
export interface PendingDeepLink {
  action: DeepLinkAction;
}

export interface DeepLinkOutcome {
  route: "/aql" | "/servers";
  /** Query for the route, e.g. the sandbox preset the server manager should set up. */
  query?: Record<string, string>;
  /** Shown after navigating, e.g. what was imported. */
  message?: string;
}

async function fetchCollection(url: string): Promise<Collection> {
  const target = resolveCollectionUrl(url);
  if (!target) throw new Error("This collection URL is not supported.");
  const response = await fetch(target, { redirect: "follow", credentials: "omit" });
  // A host may redirect, but not to somewhere the user was never shown.
  const finalUrl = new URL(response.url || target);
  if (finalUrl.protocol !== "https:" || finalUrl.hostname !== new URL(target).hostname) {
    throw new Error("The collection URL redirected to a different host, so it was not loaded.");
  }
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
  /** Parse an incoming link and, if valid, queue it for confirmation. Never fetches or applies anything. */
  function receive(raw: string): void {
    error.value = null;
    const parsed = parseDeepLink(raw);
    if (!parsed.ok) {
      error.value = parsed.error;
      pending.value = null;
      return;
    }
    pending.value = { action: parsed.action };
  }

  function dismiss() {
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

    if (action.kind === "add-sandbox") {
      // The server manager owns preset setup (one click, or a prefilled form).
      return { route: "/servers", query: { sandbox: action.presetId } };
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

    if (action.kind !== "open-collection") return null;
    // Only now, after the user confirmed, does the app contact the linked host.
    const collection = await fetchCollection(action.url);
    // Dismissed or replaced while downloading: import nothing.
    if (pending.value !== current) return null;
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

  return { pending, error, receive, dismiss, apply };
});
