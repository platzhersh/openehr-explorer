import type { Meta, StoryObj } from "@storybook/vue3-vite";
import FormatIcon from "./FormatIcon.vue";

const meta: Meta<typeof FormatIcon> = {
  title: "Components/FormatIcon",
  component: FormatIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for the AQL Runner's Format button (left-aligned text lines). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof FormatIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { FormatIcon },
    template: `<button class="btn btn-sm"><FormatIcon />Format</button>`,
  }),
};
