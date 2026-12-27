import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, within } from "storybook/test";
import { onUnmounted, ref } from "vue";
import { useRouter } from "vue-router";
import ContributionViewer from "./ContributionViewer.vue";
import { useServerStore } from "../stores/server";
import { mockTauriStores } from "../lib/storybook-tauri";

const UID = "c0ffee00-1111-4a1b-9c3f-000000000001";

const meta: Meta<typeof ContributionViewer> = {
  title: "Views/ContributionViewer",
  component: ContributionViewer,
  parameters: { layout: "fullscreen" },
};

export default meta;
type Story = StoryObj<typeof ContributionViewer>;

/** Opened from inside the app, which says where it came from in the history state. */
export const Loaded: Story = {
  render: () => ({
    components: { ContributionViewer },
    setup() {
      mockTauriStores(
        (cmd) =>
          cmd === "get_contribution"
            ? {
                contribution_uid: UID,
                audit: null,
                versions: [{ id: "composition-1::local::1", version_type: "COMPOSITION" }],
              }
            : undefined,
        () => {
          useServerStore().activeServerId = "profile-1";
        },
      );
      // The stories' memory router doesn't write window.history, so set it directly.
      const previous: unknown = window.history.state;
      window.history.replaceState({ contributionSource: "ehr_contributions_tab" }, "");
      onUnmounted(() => window.history.replaceState(previous, ""));
      const router = useRouter();
      router.addRoute({
        path: "/ehrs/:ehrId/contributions/:contributionUid",
        name: "contribution-story",
        component: { template: "<div />" },
      });
      const ready = ref(false);
      void router.push(`/ehrs/ehr-1/contributions/${UID}`).then(() => (ready.value = true));
      return { ready };
    },
    template: `<ContributionViewer v-if="ready" />`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText("composition-1::local::1")).toBeVisible();
  },
};
