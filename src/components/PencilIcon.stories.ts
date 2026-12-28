import type { Meta, StoryObj } from "@storybook/vue3-vite";
import PencilIcon from "./PencilIcon.vue";

const meta: Meta<typeof PencilIcon> = {
  title: "Components/PencilIcon",
  component: PencilIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for Edit buttons (pencil). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof PencilIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { PencilIcon },
    template: `<button class="btn btn-sm"><PencilIcon />Edit</button>`,
  }),
};
