import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, within } from "storybook/test";
import DeepLinkDialog from "./DeepLinkDialog.vue";
import { useDeepLinkStore } from "../stores/deepLink";
import { mockTauriStores } from "../lib/storybook-tauri";

const meta: Meta<typeof DeepLinkDialog> = {
  title: "Components/DeepLinkDialog",
  component: DeepLinkDialog,
};

export default meta;
type Story = StoryObj<typeof DeepLinkDialog>;

/** The server type reads as its display name, not the id carried in the link. */
export const AddServer: Story = {
  render: () => ({
    components: { DeepLinkDialog },
    setup() {
      mockTauriStores(
        () => undefined,
        () => {
          useDeepLinkStore().pending = {
            action: {
              kind: "add-server",
              name: "Sandbox",
              baseUrl: "https://cdr.example.com",
              serverType: "better_platform",
              apiPathPrefix: null,
              src: null,
            },
          };
        },
      );
    },
    template: `<DeepLinkDialog />`,
  }),
  play: async () => {
    const body = within(document.body);
    await expect(await body.findByText("Better Platform")).toBeVisible();
  },
};
