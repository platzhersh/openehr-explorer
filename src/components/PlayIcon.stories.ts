import type { Meta, StoryObj } from "@storybook/vue3-vite";
import PlayIcon from "./PlayIcon.vue";

const meta: Meta<typeof PlayIcon> = {
  title: "Components/PlayIcon",
  component: PlayIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for Run / execute buttons (play triangle). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof PlayIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { PlayIcon },
    template: `<button class="btn btn-sm"><PlayIcon />Run</button>`,
  }),
};
