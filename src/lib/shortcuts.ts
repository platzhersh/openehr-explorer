// Content of the "Keyboard shortcuts" overlay (`?`). Tab shortcuts are derived
// from `navItems`, so adding a sidebar tab updates the overlay too. Keys use
// "Mod" for Cmd (macOS) / Ctrl (elsewhere); see `keyLabel`.

import { navItems, SETTINGS_SHORTCUT_KEY, shortcutKeyForIndex } from "./navShortcuts";

export interface ShortcutEntry {
  /** Keys pressed together, e.g. `["Mod", "Shift", "I"]`; alternatives when `either` is set. */
  keys: string[];
  /** The keys are alternatives (↑ or ↓) rather than a chord. */
  either?: boolean;
  action: string;
  /** Where it applies, when not everywhere. */
  context?: string;
}

export interface ShortcutGroup {
  title: string;
  entries: ShortcutEntry[];
}

export function shortcutGroups(): ShortcutGroup[] {
  return [
    {
      title: "Go to",
      entries: [
        { keys: ["Mod", "K"], action: "Command palette: jump to any page or action" },
        ...navItems.map((item, i) => ({
          keys: ["Mod", shortcutKeyForIndex(i)],
          action: item.label,
        })),
        { keys: ["Mod", SETTINGS_SHORTCUT_KEY], action: "Settings" },
      ],
    },
    {
      title: "Actions",
      entries: [
        { keys: ["Mod", "B"], action: "Collapse / expand the sidebar" },
        { keys: ["Mod", "Shift", "I"], action: "Toggle the Request Inspector" },
        { keys: ["Mod", "Shift", "D"], action: "Open the documentation" },
        { keys: ["Mod", "Shift", "G"], action: "Open the guides" },
        { keys: ["Mod", "Enter"], action: "Run the query", context: "AQL Runner" },
        { keys: ["?"], action: "Show this list" },
        { keys: ["Esc"], action: "Close a dialog or panel" },
      ],
    },
    {
      title: "Moving around",
      entries: [
        { keys: ["Tab"], action: "Next control (Shift+Tab: previous)" },
        {
          keys: ["↑", "↓"],
          either: true,
          action: "Previous / next row",
          context: "EHR, template and saved-query lists",
        },
        { keys: ["↑", "↓"], either: true, action: "Previous / next visible row", context: "Trees" },
        { keys: ["→"], action: "Expand, or step into the first child", context: "Trees" },
        { keys: ["←"], action: "Collapse, or step to the parent", context: "Trees" },
        {
          keys: ["Home", "End"],
          either: true,
          action: "First / last row",
          context: "Lists and trees",
        },
      ],
    },
  ];
}

/** Display text for one key of a shortcut. */
export function keyLabel(key: string, mac: boolean): string {
  if (key === "Mod") return mac ? "⌘" : "Ctrl";
  if (key === "Shift") return mac ? "⇧" : "Shift";
  if (key === "Enter") return mac ? "↩" : "Enter";
  return key;
}

interface TargetLike {
  tagName?: string;
  isContentEditable?: boolean;
  closest?: (selector: string) => unknown;
}

/**
 * True when typing here is text entry, so a bare-key shortcut such as `?` must
 * not fire (text fields, selects, contenteditable such as the CodeMirror editors).
 */
export function isEditableTarget(target: TargetLike | null): boolean {
  if (!target) return false;
  const tag = target.tagName?.toUpperCase();
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
  if (target.isContentEditable) return true;
  return Boolean(target.closest?.('[contenteditable="true"], [role="textbox"]'));
}
