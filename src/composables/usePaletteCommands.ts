// Context-aware command palette entries: a view registers commands that only
// make sense while it is on screen (e.g. "Export CSV" in the AQL Runner), and
// the palette lists them ahead of the global ones. They are removed again when
// the view unmounts.

import { getCurrentScope, onScopeDispose, shallowReactive } from "vue";
import type { PaletteCommand } from "../lib/commandPalette";

type CommandSource = () => PaletteCommand[];

// Getters, not arrays, so a view can show a command only while it applies
// (a result exists, the composition isn't deleted, …) and the palette stays reactive to it.
const sources = shallowReactive(new Map<symbol, CommandSource>());

/** Commands registered by whichever views are currently mounted. */
export function contextCommands(): PaletteCommand[] {
  return [...sources.values()].flatMap((source) => source());
}

/**
 * Register commands for the lifetime of the calling component. Each command
 * needs a unique `id` (it is the only thing sent to analytics) and a `run`.
 */
export function usePaletteCommands(source: CommandSource): void {
  const key = Symbol("palette-commands");
  sources.set(key, source);
  if (getCurrentScope()) onScopeDispose(() => sources.delete(key));
}
