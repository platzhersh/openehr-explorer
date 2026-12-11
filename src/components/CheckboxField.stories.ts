import type { Meta, StoryObj } from "@storybook/vue3-vite";
import CheckboxField from "./CheckboxField.vue";

const meta: Meta<typeof CheckboxField> = {
  title: "Components/CheckboxField",
  component: CheckboxField,
  tags: ["autodocs"],
  args: { label: "Is Queryable", disabled: false, modelValue: false },
  argTypes: { modelValue: { control: "boolean" } },
};

export default meta;
type Story = StoryObj<typeof CheckboxField>;

export const Unchecked: Story = { args: { modelValue: false } };
export const Checked: Story = { args: { modelValue: true } };
export const Disabled: Story = { args: { modelValue: true, disabled: true } };
