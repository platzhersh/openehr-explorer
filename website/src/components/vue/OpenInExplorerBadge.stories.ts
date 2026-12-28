import type { Meta, StoryObj } from "@storybook/vue3-vite";
import OpenInExplorerBadge from "./OpenInExplorerBadge.vue";

const meta: Meta<typeof OpenInExplorerBadge> = {
  title: "Website/OpenInExplorerBadge",
  component: OpenInExplorerBadge,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Source of the README badge. The PNG in website/public/badge is rendered from this component with `node scripts/badge/render.mjs`.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof OpenInExplorerBadge>;

export const Default: Story = {};
