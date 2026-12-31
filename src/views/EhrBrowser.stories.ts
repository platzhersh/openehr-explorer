import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, within } from "storybook/test";
import { ref } from "vue";
import { useRouter } from "vue-router";
import EhrBrowser from "./EhrBrowser.vue";
import { useEhrStore } from "../stores/ehr";
import { useServerStore } from "../stores/server";
import { mockTauriStores } from "../lib/storybook-tauri";

const meta: Meta<typeof EhrBrowser> = {
  title: "Views/EhrBrowser",
  component: EhrBrowser,
  parameters: { layout: "fullscreen" },
};

export default meta;
type Story = StoryObj<typeof EhrBrowser>;

/** Back on `/ehrs` with an EHR still in the store: no detail panel for an EHR the URL doesn't name. */
export const ReturnedWithoutSelection: Story = {
  render: () => ({
    components: { EhrBrowser },
    setup() {
      mockTauriStores(
        (cmd) => (cmd === "list_ehrs" ? { ehrs: [], total: 0, offset: 0, limit: 20 } : undefined),
        () => {
          useServerStore().activeServerId = "profile-1";
          useEhrStore().selectedEhr = {
            ehr_id: "ehr-1",
            system_id: null,
            time_created: null,
            is_modifiable: true,
            is_queryable: true,
            subject_id: null,
            subject_namespace: null,
            compositions: [],
          };
        },
      );
      const ready = ref(false);
      void useRouter()
        .push("/ehrs")
        .then(() => (ready.value = true));
      return { ready };
    },
    template: `<EhrBrowser v-if="ready" />`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText("Select an EHR")).toBeVisible();
    await expect(canvas.queryByText("EHR Detail")).toBeNull();
  },
};
