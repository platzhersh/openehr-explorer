import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { fn } from "storybook/test";
import TemplateTagFilter from "./TemplateTagFilter.vue";

const meta: Meta<typeof TemplateTagFilter> = {
  title: "Components/TemplateTagFilter",
  component: TemplateTagFilter,
  tags: ["autodocs"],
  args: { onApply: fn(), onClear: fn() },
};

export default meta;
type Story = StoryObj<typeof TemplateTagFilter>;

export const Idle: Story = {};

export const Active: Story = { args: { active: true } };

export const Failed: Story = { args: { error: "Server returned HTTP 403: Forbidden" } };
