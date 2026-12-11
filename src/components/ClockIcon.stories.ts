import type { Meta, StoryObj } from "@storybook/vue3-vite";
import ClockIcon from "./ClockIcon.vue";

const meta: Meta<typeof ClockIcon> = {
  title: "Components/ClockIcon",
  component: ClockIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for history / point-in-time buttons (clock). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof ClockIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { ClockIcon },
    template: `<button class="btn btn-sm"><ClockIcon />History</button>`,
  }),
};
