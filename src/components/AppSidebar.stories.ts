import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, userEvent, within } from "storybook/test";
import AppSidebar from "./AppSidebar.vue";
import { mockTauriStores } from "../lib/storybook-tauri";

const meta: Meta<typeof AppSidebar> = {
  title: "Components/AppSidebar",
  component: AppSidebar,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Main navigation. Tabs and their Ctrl/Cmd+N shortcuts both come from `lib/navShortcuts.ts` (OEH-98). Holding Cmd (macOS) / Ctrl (elsewhere) for ~400 ms overlays each tab's shortcut key; releasing the key or blurring the window hides it again.",
      },
    },
  },
  render: () => ({
    components: { AppSidebar },
    setup() {
      mockTauriStores((cmd) => (cmd === "get_app_version" ? "0.0.0" : null));
    },
    template: '<div style="width: 220px; display: flex; height: 420px"><AppSidebar /></div>',
  }),
};

export default meta;
type Story = StoryObj<typeof AppSidebar>;

export const Default: Story = {};

/** Icon-only rail: labels are hidden, but every item keeps an accessible name and a tooltip. */
export const Collapsed: Story = {
  render: () => ({
    components: { AppSidebar },
    setup() {
      mockTauriStores((cmd) => (cmd === "get_app_version" ? "0.0.0" : null));
    },
    template:
      '<div style="width: 56px; display: flex; height: 520px"><AppSidebar collapsed /></div>',
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByRole("link", { name: "EHR Browser" })).toBeInTheDocument();
    await expect(canvas.queryByText("EHR Browser")).not.toBeInTheDocument();
    await expect(canvas.getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();
  },
};

/** Holding the platform modifier reveals the per-tab shortcut badges. */
export const ShortcutHintsWhileModifierHeld: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    // One shared instance so the release sees the pressed modifier.
    const user = userEvent.setup({ document: canvasElement.ownerDocument });
    const isMac = /mac/i.test(navigator.platform || "");
    await user.keyboard(isMac ? "{Meta>}" : "{Control>}");
    await new Promise((r) => setTimeout(r, 500));
    await expect(canvas.getAllByText(/^(⌘|Ctrl\+)[1-6,]$/).length).toBe(7);
    await user.keyboard(isMac ? "{/Meta}" : "{/Control}");
    await expect(canvas.queryAllByText(/^(⌘|Ctrl\+)[1-6,]$/).length).toBe(0);
  },
};
