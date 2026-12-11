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
import { profileMatchesPreset, SANDBOX_PRESETS } from "../lib/sandboxPresets";
import { useAnalytics } from "../composables/useAnalytics";
import { useSettingsStore } from "./settings";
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

/** Read a body, giving up as soon as it passes the size limit instead of buffering all of it. */
async function readLimited(response: Response): Promise<string> {
  const tooLarge = () => new Error("The collection is too large.");
  if (!response.body) {
    const text = await response.text();
    if (new TextEncoder().encode(text).length > MAX_COLLECTION_BYTES) throw tooLarge();
    return text;
  }
  const reader = response.body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > MAX_COLLECTION_BYTES) {
      await reader.cancel();
      throw tooLarge();
    }
    chunks.push(value);
  }
  const bytes = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return new TextDecoder().decode(bytes);
}

const APPLY_TIMEOUT_MS = 30_000;

async function fetchCollection(url: string, signal: AbortSignal): Promise<Collection> {
  const target = resolveCollectionUrl(url);
  if (!target) throw new Error("This collection URL is not supported.");
  // Refuse redirects outright: following one would contact a host the user was never shown.
  let response: Response;
  try {
    response = await fetch(target, { redirect: "error", credentials: "omit", signal });
  } catch {
    throw new Error(
      "Could not download the collection. The URL may be unreachable or may redirect to another host, which is not followed.",
    );
  }
  if (!response.ok) throw new Error(`Could not download the collection (HTTP ${response.status}).`);
  const text = await readLimited(response);
  const collection = parseCollection(text);
  if (!collection) {
    throw new Error("The file is not a valid openehr-explorer.json collection.");
  }
  return collection;
}

export const useDeepLinkStore = defineStore("deepLink", () => {
  const pending = ref<PendingDeepLink | null>(null);
  const error = ref<string | null>(null);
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

  /** The funnel after `deep_link_opened`: confirmed, cancelled or failed. Same fixed enums, never the content. */
  function trackOutcome(
    event: "deep_link_applied" | "deep_link_dismissed" | "deep_link_failed",
    action: PendingDeepLink["action"],
    extra?: { reason: string },
  ) {
    void useAnalytics().track(event, {
      action: action.kind,
      src: normalizeSource(action.src),
      ...extra,
    });
  }

  let applying = false;
  // Aborts the download of the link being applied when it is dismissed, or after a timeout.
  let controller: AbortController | null = null;
  /** Parse an incoming link and, if valid, queue it for confirmation. Never fetches or applies anything. */
  function receive(raw: string): void {
    // A dialog is already waiting on the user: a second link must not silently
    // swap what they are about to confirm. Ignore it and say so.
    if (pending.value || applying) {
      error.value = "Another link is waiting for confirmation. Finish or cancel it first.";
      return;
    }
    error.value = null;
    const parsed = parseDeepLink(raw);
    if (!parsed.ok) {
      // Broken links in the wild; no action or source is known, and the text is never sent.
      void useAnalytics().track("deep_link_failed", { reason: "invalid_link" });
      error.value = parsed.error;
      pending.value = null;
      return;
    }
    trackOpen({ action: parsed.action.kind, src: normalizeSource(parsed.action.src) });
    pending.value = { action: parsed.action };
  }

  function dismiss() {
    if (pending.value) trackOutcome("deep_link_dismissed", pending.value.action);
    controller?.abort();
    pending.value = null;
    error.value = null;
  }

  /** Apply the confirmed link and say where to go next. */
  async function apply(): Promise<DeepLinkOutcome | null> {
    const current = pending.value;
    if (!current || applying) return null;
    applying = true;
    const ctrl = new AbortController();
    controller = ctrl;
    // A host that accepts the connection but never answers must not block later links.
    const timer = setTimeout(() => ctrl.abort(), APPLY_TIMEOUT_MS);
    try {
      // Stays pending if applying throws, so the dialog can show the failure and retry.
      const outcome = await applyAction(current, ctrl.signal);
      if (pending.value === current) {
        pending.value = null;
        // Not counted when dismissed meanwhile: the dismissal already was.
        if (outcome) trackOutcome("deep_link_applied", current.action);
      }
      return outcome;
    } catch (e) {
      // Dismissed meanwhile (which aborts the download): nothing to report.
      if (pending.value !== current) return null;
      trackOutcome("deep_link_failed", current.action, { reason: "apply_failed" });
      throw e;
    } finally {
      clearTimeout(timer);
      if (controller === ctrl) controller = null;
      applying = false;
    }
  }

  function applySandbox(presetId: string): DeepLinkOutcome {
    // Already set up: select it and say so. Selecting a profile that is
    // already active changes nothing on screen, so without the message the
    // confirmed link would look as if it did nothing.
    const preset = SANDBOX_PRESETS.find((p) => p.id === presetId);
    const serverStore = useServerStore();
    const existing = preset && serverStore.profiles.find((p) => profileMatchesPreset(p, preset));
    if (existing) {
      serverStore.setActiveServer(existing.id);
      return { route: "/servers", message: `"${existing.name}" is already set up; selected it.` };
    }
    // The server manager owns the rest of preset setup (one click, or a prefilled form).
    return { route: "/servers", query: { sandbox: presetId } };
  }

  async function applyAction(
    current: PendingDeepLink,
    signal: AbortSignal,
  ): Promise<DeepLinkOutcome | null> {
    const { action } = current;

    if (action.kind === "open-query") {
      useQueryStore().queryText = action.aql;
      return { route: "/aql" };
    }

    if (action.kind === "add-sandbox") return applySandbox(action.presetId);

    const serverStore = useServerStore();
    if (action.kind === "add-server") {
      // Reuse a profile only when it is the same server set up the same way; a
      // different type or API path prefix is a different profile.
      const existing = serverStore.profiles.find(
        (p) =>
          trimTrailingSlashes(p.base_url) === action.baseUrl &&
          p.server_type === action.serverType &&
          (p.api_path_prefix ?? null) === action.apiPathPrefix,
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
      // Dismissed while the (non-cancellable) save ran: keep the profile, but do
      // not select it or navigate.
      if (pending.value !== current) return null;
      serverStore.setActiveServer(id);
      return {
        route: "/servers",
        message: `Added "${action.name}". Add credentials by editing the profile if it needs any.`,
      };
    }

    if (action.kind !== "open-collection") return null;
    // Only now, after the user confirmed, does the app contact the linked host.
    const collection = await fetchCollection(action.url, signal);
    // Dismissed or replaced while downloading: import nothing.
    if (pending.value !== current) return null;
    const queryStore = useQueryStore();
    await queryStore.loadSavedQueries();
    if (pending.value !== current) return null;
    const known = new Set(queryStore.savedQueries.map((q) => `${q.name}\n${q.query}`));
    let added = 0;
    for (const item of collection.queries) {
      // Stop as soon as the link is dismissed or replaced; what was saved stays.
      if (pending.value !== current) return null;
      const key = `${item.name}\n${item.query}`;
      if (known.has(key)) continue;
      const saved: SavedQuery = {
        id: crypto.randomUUID(),
        name: item.name,
        query: item.query,
        server_id: null,
        created_at: new Date().toISOString(),
      };
      await queryStore.saveQuery(saved);
      // After the save, so a failed one can be retried; also skips duplicates inside the file.
      known.add(key);
      added++;
    }
    return { route: "/aql", message: `Imported ${added} of ${collection.queries.length} queries.` };
  }

  return { pending, error, receive, dismiss, apply, flushDeferredAnalytics };
});
