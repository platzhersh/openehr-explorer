// Recently opened EHRs and templates for the command palette (OEH-193). Kept in
// localStorage on this machine only, per server (IDs are server-specific). They are
// never sent anywhere: the palette reports a fixed command id, not the item (ADR-0018).

import { ref } from "vue";
import type { RecentItem } from "../lib/commandPalette";

const STORAGE_KEY = "palette-recent-items";
/** Most items remembered per server, newest first. */
export const MAX_RECENT_ITEMS = 8;

type Stored = Record<string, RecentItem[]>;

function isRecentItem(value: unknown): value is RecentItem {
  if (typeof value !== "object" || value === null) return false;
  const { kind, id } = value as Record<string, unknown>;
  return (kind === "ehr" || kind === "template") && typeof id === "string" && id.length > 0;
}

// Storage can be denied, full or hold something else; the list then just lives in memory.
function read(): Stored {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) return {};
    const result: Stored = {};
    for (const [serverId, items] of Object.entries(parsed)) {
      if (Array.isArray(items)) result[serverId] = items.filter(isRecentItem);
    }
    return result;
  } catch {
    return {};
  }
}

function write(stored: Stored) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(stored));
  } catch {
    // Keep the in-memory list when persistence fails.
  }
}

const stored = ref<Stored>(read());

/** Remember `item` as the most recent one on `serverId`, moving it up if already known. */
export function recordRecent(serverId: string, item: RecentItem) {
  const others = (stored.value[serverId] ?? []).filter(
    (x) => !(x.kind === item.kind && x.id === item.id),
  );
  stored.value = { ...stored.value, [serverId]: [item, ...others].slice(0, MAX_RECENT_ITEMS) };
  write(stored.value);
}

/** Newest first; empty without an active server. */
export function recentItems(serverId: string | null): RecentItem[] {
  return serverId ? (stored.value[serverId] ?? []) : [];
}

/** Forget everything, on every server. */
export function clearRecent() {
  stored.value = {};
  write(stored.value);
}
