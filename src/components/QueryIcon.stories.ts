import type { Meta, StoryObj } from "@storybook/vue3-vite";
import QueryIcon from "./QueryIcon.vue";

const meta: Meta<typeof QueryIcon> = {
  title: "Components/QueryIcon",
  component: QueryIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Static inline SVG used in the sidebar navigation (AQL query prompt). No props, inherits color via `currentColor`.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof QueryIcon>;

export const Default: Story = {};
