import type { Meta, StoryObj } from "@storybook/vue3-vite";
import RadioField from "./RadioField.vue";

const meta: Meta<typeof RadioField> = {
  title: "Components/RadioField",
  component: RadioField,
  tags: ["autodocs"],
  args: { label: "GitHub", value: "github", name: "story", disabled: false, modelValue: null },
};

export default meta;
type Story = StoryObj<typeof RadioField>;

export const Unselected: Story = { args: { modelValue: null } };
export const Selected: Story = { args: { modelValue: "github" } };
export const Disabled: Story = { args: { modelValue: "github", disabled: true } };
