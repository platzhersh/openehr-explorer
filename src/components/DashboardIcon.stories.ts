import type { Meta, StoryObj } from "@storybook/vue3-vite";
import DashboardIcon from "./DashboardIcon.vue";

const meta: Meta<typeof DashboardIcon> = {
  title: "Components/DashboardIcon",
  component: DashboardIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Static inline SVG used in the sidebar navigation (Overview/dashboard grid). No props, inherits color via `currentColor`.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof DashboardIcon>;

export const Default: Story = {};
