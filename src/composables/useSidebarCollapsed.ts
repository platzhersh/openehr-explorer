import { ref } from "vue";

const STORAGE_KEY = "sidebar-collapsed";

// Storage can be denied or full; the preference then just lives in memory.
function readStored(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

// Module-level so the sidebar, the Ctrl/Cmd+B shortcut and the command palette
// all share one state. Remembered across launches.
const collapsed = ref(readStored());

function toggle() {
  collapsed.value = !collapsed.value;
  try {
    localStorage.setItem(STORAGE_KEY, collapsed.value ? "1" : "0");
  } catch {
    // Keep the in-memory state when persistence fails.
  }
}

export function useSidebarCollapsed() {
  return { collapsed, toggle };
}
