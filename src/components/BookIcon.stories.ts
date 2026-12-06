import type { Meta, StoryObj } from "@storybook/vue3-vite";
import BookIcon from "./BookIcon.vue";

const meta: Meta<typeof BookIcon> = {
  title: "Components/BookIcon",
  component: BookIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Static inline SVG used in the sidebar navigation (Terminology book). No props, inherits color via `currentColor`.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof BookIcon>;

export const Default: Story = {};
