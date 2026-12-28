// Command palette (Ctrl/Cmd+K): the list of quick actions and the matcher that
// ranks them. Kept free of Vue so it is unit-testable; the component only
// renders and the router performs the navigation.

import type { RouteLocationRaw } from "vue-router";
import { navItems, shortcutKeyForIndex, SETTINGS_SHORTCUT_KEY } from "./navShortcuts";

export interface PaletteCommand {
  id: string;
  label: string;
  /** Extra words that should find this command (e.g. "aql" for the AQL runner). */
  keywords: string[];
  /** Shown right-aligned, e.g. the Ctrl/Cmd+N tab shortcut ("2"). */
  shortcutKey?: string;
  /** The shortcut also needs Shift (Ctrl/Cmd+Shift+I). */
  shortcutShift?: boolean;
  /** The key is pressed on its own, without Ctrl/Cmd (the `?` shortcuts list). */
  shortcutBare?: boolean;
  /** Present when the command first asks for a value (e.g. a search term). */
  prompt?: { label: string; placeholder: string; optional?: boolean };
  /** Present when the command first asks you to pick one of a dynamic list (saved queries, servers). */
  pick?: { label: string; placeholder: string; empty: string };
  /** Where to go; receives the entered value for prompting commands. Absent for pure actions. */
  to?: (value: string) => RouteLocationRaw;
  /** Something to do instead of (or as well as) navigating; performed by the palette component. */
  action?: PaletteAction;
  /** Opens this address in the system browser. */
  externalUrl?: string;
  /**
   * Sent to analytics instead of `id` when the id contains something the user typed or opened
   * (recent items carry an EHR or template ID). ADR-0018: only fixed command names, never IDs.
   */
  analyticsId?: string;
  /** Context-aware commands registered by a view (see `usePaletteCommands`); runs the view's own code. */
  run?: () => void | Promise<void>;
}

/** Side effects the palette can trigger directly. */
export type PaletteAction =
  | "open-docs"
  | "open-guides"
  | "show-whats-new"
  | "toggle-inspector"
  | "clear-inspector"
  | "toggle-sidebar"
  | "show-shortcuts"
  | "copy-server-url"
  | "reveal-config-dir"
  | "clear-recent";

/** An EHR or template opened earlier on a server, offered again at the top of the palette. */
export interface RecentItem {
  kind: "ehr" | "template";
  id: string;
}

const REPO_URL = "https://github.com/platzhersh/openehr-explorer";

/** The EHR or template a route shows, if any (EHR detail and template detail pages). */
export function recentItemForRoute(
  name: unknown,
  params: Record<string, unknown>,
): RecentItem | null {
  if (name === "ehr-detail" && typeof params.ehrId === "string" && params.ehrId) {
    return { kind: "ehr", id: params.ehrId };
  }
  if (name === "template-detail" && typeof params.templateId === "string" && params.templateId) {
    return { kind: "template", id: params.templateId };
  }
  return null;
}

/** The palette entry that reopens a recent item. Analytics see only the fixed `recent:<kind>`. */
export function recentCommand(item: RecentItem): PaletteCommand {
  const label = item.kind === "ehr" ? "EHR" : "template";
  const base = item.kind === "ehr" ? "/ehrs" : "/templates";
  return {
    id: `recent:${item.kind}:${item.id}`,
    analyticsId: `recent:${item.kind}`,
    label: `Recent ${label}: ${item.id}`,
    keywords: ["recent", "history", "last", "reopen", label, item.id],
    to: () => `${base}/${encodeURIComponent(item.id)}`,
  };
}

/** One selectable entry of a `pick` command's list. */
export interface PaletteChoice {
  id: string;
  label: string;
  /** Secondary text shown muted after the label. */
  detail?: string;
}

const navCommands: PaletteCommand[] = navItems.map((item, i) => ({
  id: `go:${item.path}`,
  label: `Go to ${item.label}`,
  keywords: [item.label, item.path.slice(1)],
  shortcutKey: shortcutKeyForIndex(i),
  to: () => item.path,
}));

export const paletteCommands: readonly PaletteCommand[] = [
  ...navCommands,
  {
    id: "go:/settings",
    label: "Go to Settings",
    keywords: ["settings", "preferences", "options"],
    shortcutKey: SETTINGS_SHORTCUT_KEY,
    to: () => "/settings",
  },
  {
    id: "ehr:search",
    label: "Search EHRs",
    keywords: ["find", "filter", "subject", "ehr"],
    prompt: {
      label: "Search EHRs",
      placeholder: "EHR ID prefix or subject:ID, namespace:…, created-after:…",
      optional: true,
    },
    // Consumed (and removed) by EhrBrowser, which runs it like a typed search.
    to: (value) => ({ path: "/ehrs", query: { search: value.trim() } }),
  },
  {
    id: "ehr:open",
    label: "Open EHR by ID",
    keywords: ["ehr", "id", "uuid", "goto"],
    prompt: { label: "Open EHR", placeholder: "EHR ID (UUID)" },
    to: (value) => `/ehrs/${encodeURIComponent(value.trim())}`,
  },
  {
    id: "template:open",
    label: "Open template by ID",
    keywords: ["template", "opt", "web template"],
    prompt: { label: "Open template", placeholder: "Template ID" },
    to: (value) => `/templates/${encodeURIComponent(value.trim())}`,
  },
  {
    id: "composition:open",
    label: "Open composition by UID",
    keywords: ["composition", "uid", "uuid", "goto", "viewer"],
    prompt: {
      label: "Open composition",
      placeholder: "<EHR ID> <composition UID>",
    },
    // Two space-separated IDs (a composition lives under an EHR); a lone EHR ID opens that EHR.
    to: (value) => {
      const [ehrId, uid] = value.trim().split(/\s+/);
      const ehr = `/ehrs/${encodeURIComponent(ehrId ?? "")}`;
      return uid ? `${ehr}/compositions/${encodeURIComponent(uid)}` : ehr;
    },
  },
  {
    id: "composition:new",
    label: "New composition from template",
    keywords: ["create", "add", "template", "compose", "form", "composition"],
    pick: {
      label: "New composition",
      placeholder: "Pick a template",
      empty: "No templates on this server",
    },
    // The chosen choice id is the template ID.
    to: (templateId) => `/compose/${encodeURIComponent(templateId)}`,
  },
  {
    id: "query:run",
    label: "Run saved query",
    keywords: ["aql", "execute", "saved", "query"],
    pick: {
      label: "Run saved query",
      placeholder: "Pick a saved query to run",
      empty: "No saved queries for this server",
    },
    // The chosen query is put into the editor first; `run=1` makes the runner execute it.
    to: () => ({ path: "/aql", query: { run: "1" } }),
  },
  {
    id: "server:switch",
    label: "Switch server",
    keywords: ["server", "profile", "connection", "cdr", "change"],
    pick: {
      label: "Switch server",
      placeholder: "Pick a server profile",
      empty: "No servers configured",
    },
    // Switching only changes the active profile; the current page stays open.
    to: () => ({}),
  },
  {
    id: "server:add",
    label: "Add server",
    keywords: ["server", "profile", "connection", "cdr", "new", "create", "connect"],
    // Consumed (and removed) by ServerManager, which opens the add-server dialog.
    to: () => ({ path: "/servers", query: { new: "1" } }),
  },
  {
    id: "server:test",
    label: "Test connection to active server",
    keywords: ["server", "connection", "ping", "check", "status", "health"],
    // Consumed (and removed) by ServerManager, which tests the active profile on its card.
    to: () => ({ path: "/servers", query: { test: "1" } }),
  },
  {
    id: "tour:start",
    label: "Start a feature tour",
    keywords: ["tour", "tutorial", "guide", "walkthrough", "onboarding", "help", "replay"],
    pick: {
      label: "Start a tour",
      placeholder: "Pick a tour",
      empty: "No tours available",
    },
    // The palette navigates to the tour's screen and starts it; nothing to route here.
    to: () => ({}),
  },
  {
    id: "app:docs",
    label: "Open documentation",
    keywords: ["docs", "help", "manual", "guide"],
    shortcutKey: "D",
    shortcutShift: true,
    action: "open-docs",
  },
  {
    id: "app:guides",
    label: "Open guides",
    keywords: ["guide", "tutorial", "article", "learn", "help", "example"],
    shortcutKey: "G",
    shortcutShift: true,
    action: "open-guides",
  },
  {
    id: "app:update",
    label: "Check for updates",
    keywords: ["update", "upgrade", "version", "release"],
    // Settings runs the check and shows the result (up to date / available / failed).
    to: () => ({ path: "/settings", query: { checkUpdates: "1" } }),
  },
  {
    id: "app:whats-new",
    label: "Show What's New",
    keywords: ["changelog", "release notes", "news", "new features", "version"],
    action: "show-whats-new",
  },
  {
    id: "app:shortcuts",
    label: "Keyboard shortcuts",
    keywords: ["keyboard", "shortcuts", "keys", "hotkeys", "bindings", "cheat sheet"],
    shortcutKey: "?",
    shortcutBare: true,
    action: "show-shortcuts",
  },
  {
    id: "sidebar:toggle",
    label: "Toggle sidebar",
    keywords: ["sidebar", "collapse", "expand", "minimize", "navigation", "icons", "hide", "show"],
    shortcutKey: "B",
    action: "toggle-sidebar",
  },
  {
    id: "link:github",
    label: "Open GitHub repository",
    keywords: ["github", "source", "code", "repo", "repository"],
    externalUrl: REPO_URL,
  },
  {
    id: "link:issue",
    label: "Report an issue",
    keywords: ["bug", "feedback", "problem", "feature request", "github", "issues"],
    externalUrl: `${REPO_URL}/issues/new/choose`,
  },
  {
    id: "link:specs",
    label: "Open openEHR specifications",
    keywords: ["openehr", "spec", "specification", "reference", "rm", "aql", "standard"],
    externalUrl: "https://specifications.openehr.org",
  },
  {
    id: "link:changelog",
    label: "Open changelog",
    keywords: ["changelog", "release notes", "versions", "history", "website"],
    externalUrl: "https://openehr-explorer.dev/docs.html#changelog",
  },
  {
    id: "server:copy-url",
    label: "Copy active server URL",
    keywords: ["server", "url", "address", "base url", "clipboard", "endpoint", "link"],
    action: "copy-server-url",
  },
  {
    id: "app:config-dir",
    label: "Reveal config folder",
    keywords: ["config", "settings", "profiles.json", "folder", "directory", "files", "debug"],
    action: "reveal-config-dir",
  },
  {
    id: "recent:clear",
    label: "Clear recent items",
    keywords: ["recent", "history", "forget", "reset", "privacy"],
    action: "clear-recent",
  },
  {
    id: "inspector:toggle",
    label: "Toggle Request Inspector",
    keywords: ["inspector", "requests", "http", "log", "debug", "show", "hide"],
    shortcutKey: "I",
    shortcutShift: true,
    action: "toggle-inspector",
  },
  {
    id: "inspector:clear",
    label: "Clear Request Inspector history",
    keywords: ["inspector", "requests", "log", "history", "clear", "delete"],
    // Asks for confirmation in the inspector, like its own Clear button.
    action: "clear-inspector",
  },
];

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, String.raw`\$&`);
}

/**
 * Score `query` against `text`: higher is better, null means no match.
 * Prefix and word-start matches beat plain substrings, which beat subsequences.
 */
export function scoreText(query: string, text: string): number | null {
  const q = query.toLowerCase();
  const t = text.toLowerCase();
  if (!q) return 0;
  if (t === q) return 1000;
  if (t.startsWith(q)) return 900 - t.length;
  const wordStart = t.search(new RegExp(`(^|[^a-z0-9])${escapeRegExp(q)}`));
  if (wordStart !== -1) return 700 - wordStart;
  const idx = t.indexOf(q);
  if (idx !== -1) return 500 - idx;
  // Subsequence: every query char appears in order; tighter spans score higher.
  let pos = -1;
  let first = -1;
  for (const ch of q) {
    pos = t.indexOf(ch, pos + 1);
    if (pos === -1) return null;
    if (first === -1) first = pos;
  }
  return 200 - (pos - first);
}

function scoreCommand(query: string, cmd: PaletteCommand): number | null {
  // Every whitespace-separated word must match the label or a keyword.
  let total = 0;
  for (const word of query.trim().split(/\s+/).filter(Boolean)) {
    // The label beats keyword hits.
    const texts = [cmd.label, ...cmd.keywords];
    const scores: number[] = [];
    texts.forEach((text, i) => {
      const s = scoreText(word, text);
      if (s !== null) scores.push(i === 0 ? s : s - 50);
    });
    if (scores.length === 0) return null;
    total += Math.max(...scores);
  }
  return total;
}

/** Commands matching `query`, best first; the full list (in order) for an empty query. */
export function filterCommands(
  query: string,
  commands: readonly PaletteCommand[] = paletteCommands,
): PaletteCommand[] {
  if (!query.trim()) return [...commands];
  return commands
    .map((cmd, order) => ({ cmd, order, score: scoreCommand(query, cmd) }))
    .filter((r): r is { cmd: PaletteCommand; order: number; score: number } => r.score !== null)
    .sort((a, b) => b.score - a.score || a.order - b.order)
    .map((r) => r.cmd);
}

/** Choices matching `query` (by label or detail), best first; all, in order, for an empty query. */
export function filterChoices(query: string, choices: readonly PaletteChoice[]): PaletteChoice[] {
  if (!query.trim()) return [...choices];
  const words = query.trim().split(/\s+/);
  return choices
    .map((choice, order) => {
      let total = 0;
      for (const word of words) {
        const label = scoreText(word, choice.label);
        const detail = scoreText(word, choice.detail ?? "");
        const best = Math.max(label ?? -Infinity, (detail ?? -Infinity) - 50);
        if (best === -Infinity) return null;
        total += best;
      }
      return { choice, order, score: total };
    })
    .filter((r): r is { choice: PaletteChoice; order: number; score: number } => r !== null)
    .sort((a, b) => b.score - a.score || a.order - b.order)
    .map((r) => r.choice);
}
