import type { Meta, StoryObj } from "@storybook/vue3-vite";
import ArrowLeftIcon from "./ArrowLeftIcon.vue";

const meta: Meta<typeof ArrowLeftIcon> = {
  title: "Components/ArrowLeftIcon",
  component: ArrowLeftIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for Back buttons (left arrow). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof ArrowLeftIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { ArrowLeftIcon },
    template: `<button class="btn btn-sm"><ArrowLeftIcon />Back</button>`,
  }),
};
