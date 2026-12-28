import type { Meta, StoryObj } from "@storybook/vue3-vite";
import DownloadIcon from "./DownloadIcon.vue";

const meta: Meta<typeof DownloadIcon> = {
  title: "Components/DownloadIcon",
  component: DownloadIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Icon for Download / Export buttons (arrow into a tray). Static inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof DownloadIcon>;

export const Default: Story = {};

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { DownloadIcon },
    template: `<button class="btn btn-sm"><DownloadIcon />Export</button>`,
  }),
};
