import type { Meta, StoryObj } from "@storybook/vue3-vite";
import ShareIcon from "./ShareIcon.vue";

const meta: Meta<typeof ShareIcon> = {
  title: "Components/ShareIcon",
  component: ShareIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for Share / copy-link buttons (three linked nodes). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof ShareIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { ShareIcon },
    template: `<button class="btn btn-sm"><ShareIcon />Share</button>`,
  }),
};
