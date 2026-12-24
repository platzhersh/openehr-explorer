import { ref } from "vue";

// Module-level so the `?` key, the command palette and the dialog itself share
// one open state without prop drilling through App.vue.
const open = ref(false);

export function useShortcutsDialog() {
  return {
    open,
    show: () => {
      open.value = true;
    },
    hide: () => {
      open.value = false;
    },
  };
}
