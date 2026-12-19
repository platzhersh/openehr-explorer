import type { Meta, StoryObj } from "@storybook/vue3-vite";
import CheckIcon from "./CheckIcon.vue";

const meta: Meta<typeof CheckIcon> = {
  title: "Components/CheckIcon",
  component: CheckIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for confirmed / active states (check mark). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof CheckIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { CheckIcon },
    template: `<button class="btn btn-sm"><CheckIcon />Active</button>`,
  }),
};
