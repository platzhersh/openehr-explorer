import type { Meta, StoryObj } from "@storybook/vue3-vite";
import SaveIcon from "./SaveIcon.vue";

const meta: Meta<typeof SaveIcon> = {
  title: "Components/SaveIcon",
  component: SaveIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for Save buttons (floppy disk). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof SaveIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { SaveIcon },
    template: `<button class="btn btn-sm"><SaveIcon />Save</button>`,
  }),
};
