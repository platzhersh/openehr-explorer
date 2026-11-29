import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { fn } from "storybook/test";
import TemplateRetireConfirmDialog from "./TemplateRetireConfirmDialog.vue";

const meta: Meta<typeof TemplateRetireConfirmDialog> = {
  title: "Components/TemplateRetireConfirmDialog",
  component: TemplateRetireConfirmDialog,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Confirmation before a template is retired on the server (Better Platform). Cancel is focused by default.",
      },
    },
  },
  args: {
    action: "retire",
    templateId: "International_Patient_Summary.v1",
    serverName: "Local Better",
    onConfirm: fn(),
    onCancel: fn(),
  },
};

export default meta;
type Story = StoryObj<typeof TemplateRetireConfirmDialog>;

export const Default: Story = {};

/** The server refused, e.g. because the template is already retired. */
export const WithError: Story = {
  args: {
    error: "Retire failed (HTTP 409): the template is already retired",
  },
};

/** Reversing a retirement. */
export const Unretire: Story = {
  args: { action: "unretire" },
};
