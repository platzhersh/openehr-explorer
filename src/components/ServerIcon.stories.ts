import type { Meta, StoryObj } from "@storybook/vue3-vite";
import ServerIcon from "./ServerIcon.vue";

const meta: Meta<typeof ServerIcon> = {
  title: "Components/ServerIcon",
  component: ServerIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Static inline SVG used in the sidebar navigation (Servers rack). No props, inherits color via `currentColor`.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof ServerIcon>;

export const Default: Story = {};
