import type { Meta, StoryObj } from "@storybook/vue3-vite";
import StarIcon from "./StarIcon.vue";

const meta: Meta<typeof StarIcon> = {
  title: "Components/StarIcon",
  component: StarIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Star icon for the 'default' toggle: outlined by default, filled with `filled`. Inline SVG in `currentColor`; decorative (aria-hidden), so the button keeps its own text label.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof StarIcon>;

export const Default: Story = {};
export const Filled: Story = { args: { filled: true } };

/** How it's used: inline inside a themed button, at its native 14x14 size. */
export const InButton: Story = {
  render: () => ({
    components: { StarIcon },
    template: `<button class="btn btn-sm"><StarIcon filled />Default</button>`,
  }),
};
