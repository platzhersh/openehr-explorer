import type { Meta, StoryObj } from "@storybook/vue3-vite";
import PathsIcon from "./PathsIcon.vue";

const meta: Meta<typeof PathsIcon> = {
  title: "Components/PathsIcon",
  component: PathsIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for the composition 'Show Paths' toggle (tree of nested paths). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof PathsIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { PathsIcon },
    template: `<button class="btn btn-sm"><PathsIcon />Paths</button>`,
  }),
};
