import type { Meta, StoryObj } from "@storybook/vue3-vite";
import TemplateTags from "./TemplateTags.vue";

const meta: Meta<typeof TemplateTags> = {
  title: "Components/TemplateTags",
  component: TemplateTags,
  tags: ["autodocs"],
};

export default meta;
type Story = StoryObj<typeof TemplateTags>;

export const WithTags: Story = {
  args: { tags: { ward: ["icu", "emergency"], wound: [] } },
};
