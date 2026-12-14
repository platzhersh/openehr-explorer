import { ref } from "vue";

const STORAGE_KEY = "sidebar-collapsed";

// Module-level so the sidebar, the Ctrl/Cmd+B shortcut and the command palette
// all share one state. Remembered across launches.
const collapsed = ref(localStorage.getItem(STORAGE_KEY) === "1");

function toggle() {
  collapsed.value = !collapsed.value;
  localStorage.setItem(STORAGE_KEY, collapsed.value ? "1" : "0");
}

export function useSidebarCollapsed() {
  return { collapsed, toggle };
}
