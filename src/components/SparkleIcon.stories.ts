import type { Meta, StoryObj } from "@storybook/vue3-vite";
import SparkleIcon from "./SparkleIcon.vue";

const meta: Meta<typeof SparkleIcon> = {
  title: "Components/SparkleIcon",
  component: SparkleIcon,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Decorative inline SVG sparkle for 'do this for me' actions, e.g. the server form's **Auto-detect** button. No props: stroke-drawn in `currentColor`, so it follows the surrounding text color.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof SparkleIcon>;

export const Default: Story = {};
