// Lets a view open the command palette on its "pick a template" step, keeping
// the EHR the composition is for. App.vue opens the palette, the palette consumes it.
import { ref } from "vue";

export const newCompositionRequest = ref<{ ehrId?: string } | null>(null);

export function requestNewComposition(ehrId?: string) {
  newCompositionRequest.value = { ehrId };
}
