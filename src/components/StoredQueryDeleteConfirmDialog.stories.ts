import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { fn } from "storybook/test";
import StoredQueryDeleteConfirmDialog from "./StoredQueryDeleteConfirmDialog.vue";

const meta: Meta<typeof StoredQueryDeleteConfirmDialog> = {
  title: "Components/StoredQueryDeleteConfirmDialog",
  component: StoredQueryDeleteConfirmDialog,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Explicit confirmation before one version of a stored query is permanently deleted from the server. Cancel is focused by default.",
      },
    },
  },
  args: {
    queryName: "org.example::open_encounters",
    version: "1.0.0",
    serverName: "Local EHRBase",
    onConfirm: fn(),
    onCancel: fn(),
  },
};

export default meta;
type Story = StoryObj<typeof StoredQueryDeleteConfirmDialog>;

export const Default: Story = {};

/** The server refused, e.g. because the account is not an admin. */
export const WithError: Story = {
  args: {
    error:
      "Delete failed (HTTP 403): the account needs admin rights; add admin credentials to the server profile",
  },
};
