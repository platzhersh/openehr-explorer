import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, userEvent, waitFor, within } from "storybook/test";
import KeyboardShortcutsDialog from "./KeyboardShortcutsDialog.vue";
import { navItems } from "../lib/navShortcuts";
import { useShortcutsDialog } from "../composables/useShortcutsDialog";

const meta: Meta<typeof KeyboardShortcutsDialog> = {
  title: "Components/KeyboardShortcutsDialog",
  component: KeyboardShortcutsDialog,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "The `?` overlay listing every keyboard shortcut. Generated from `lib/shortcuts.ts`, so the sidebar tab shortcuts stay in sync with `navItems`. A native modal `<dialog>`: Escape or Close dismisses it and focus returns to where it was opened from.",
      },
    },
  },
  render: () => ({
    components: { KeyboardShortcutsDialog },
    setup() {
      useShortcutsDialog().show();
    },
    template: "<KeyboardShortcutsDialog />",
  }),
};

export default meta;
type Story = StoryObj<typeof KeyboardShortcutsDialog>;

/** Every sidebar tab is listed, along with the palette, inspector and navigation keys. */
export const Default: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const dialog = await canvas.findByRole("dialog", { name: /keyboard shortcuts/i });
    for (const item of navItems) {
      await expect(within(dialog).getAllByText(item.label)[0]).toBeVisible();
    }
    await expect(within(dialog).getByText(/command palette/i)).toBeVisible();
    await expect(within(dialog).getByText(/request inspector/i)).toBeVisible();
    await expect(within(dialog).getAllByText("Trees")[0]).toBeVisible();
  },
};

/** Close dismisses the dialog and clears the shared open state (Escape takes the same
 *  path through the native `close` event, but synthetic key events can't trigger it). */
export const CloseButtonCloses: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const dialog = await canvas.findByRole("dialog", { name: /keyboard shortcuts/i });
    await expect(useShortcutsDialog().open.value).toBe(true);
    await userEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(useShortcutsDialog().open.value).toBe(false));
  },
};
