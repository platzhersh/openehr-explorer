import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import SplitButton from "./SplitButton.vue";

const items = [
  { id: "ehrbase_public", label: "EHRbase Sandbox", description: "No account needed" },
  { id: "ferroehr_public", label: "FerroEHR Sandbox", description: "Needs credentials" },
];

const meta = {
  title: "Components/SplitButton",
  component: SplitButton,
  args: { items, menuLabel: "Add a sandbox server", onPrimary: fn(), onSelect: fn() },
  render: (args) => ({
    components: { SplitButton },
    setup: () => ({ args }),
    template: `<div style="padding: 16px 16px 120px; display: flex; justify-content: flex-end">
      <SplitButton v-bind="args" @primary="args.onPrimary" @select="args.onSelect">Add Server</SplitButton>
    </div>`,
  }),
} satisfies Meta<typeof SplitButton>;

export default meta;
type Story = StoryObj<typeof meta>;

export const MainAction: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: "Add Server" }));
    await expect(args.onPrimary).toHaveBeenCalledOnce();
    await expect(args.onSelect).not.toHaveBeenCalled();
  },
};

export const MenuOpen: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    const arrow = canvas.getByRole("button", { name: "Add a sandbox server" });
    await userEvent.click(arrow);
    await expect(arrow).toHaveAttribute("aria-expanded", "true");
    await userEvent.click(await canvas.findByRole("menuitem", { name: /FerroEHR Sandbox/ }));
    await expect(args.onSelect).toHaveBeenCalledWith("ferroehr_public");
    await expect(arrow).toHaveAttribute("aria-expanded", "false");
  },
};
