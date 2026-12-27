import type { Meta, StoryObj } from "@storybook/vue3-vite";
import InfoTip from "./InfoTip.vue";

const meta: Meta<typeof InfoTip> = {
  title: "Components/InfoTip",
  component: InfoTip,
  tags: ["autodocs"],
  args: {
    label: "About the User-Agent",
    text: "Sent so server operators can tell which client is connecting.",
  },
};

export default meta;
type Story = StoryObj<typeof InfoTip>;

export const Default: Story = {};
