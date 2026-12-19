import type { Meta, StoryObj } from "@storybook/vue3-vite";
import PlugIcon from "./PlugIcon.vue";

const meta: Meta<typeof PlugIcon> = {
  title: "Components/PlugIcon",
  component: PlugIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for 'Test connection' buttons (plug). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof PlugIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { PlugIcon },
    template: `<button class="btn btn-sm"><PlugIcon />Test</button>`,
  }),
};
