import { computed, ref } from "vue";

const STORAGE_KEY = "sidebar-collapsed";
/** Below this window width the sidebar starts as an icon rail to leave room for the view. */
export const NARROW_QUERY = "(max-width: 1099px)";

// Storage can be denied or full; the preference then just lives in memory.
function readStored(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

// Module-level so the sidebar, the Ctrl/Cmd+B shortcut and the command palette
// all share one state. `preferred` is remembered across launches and applies to
// wide windows; `narrowChoice` only lasts until the window is widened again.
const preferred = ref(readStored());
const narrowChoice = ref(true);
const media = typeof window === "undefined" ? undefined : window.matchMedia?.(NARROW_QUERY);
const narrow = ref(media?.matches ?? false);
media?.addEventListener("change", (e) => {
  narrow.value = e.matches;
  narrowChoice.value = true;
});

const collapsed = computed(() => (narrow.value ? narrowChoice.value : preferred.value));

function toggle() {
  if (narrow.value) {
    narrowChoice.value = !narrowChoice.value;
    return;
  }
  preferred.value = !preferred.value;
  try {
    localStorage.setItem(STORAGE_KEY, preferred.value ? "1" : "0");
  } catch {
    // Keep the in-memory state when persistence fails.
  }
}

export function useSidebarCollapsed() {
  return { collapsed, toggle };
}
