import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import SandboxPresets from "./SandboxPresets.vue";

const meta = {
  title: "Components/SandboxPresets",
  component: SandboxPresets,
  args: { onSelect: fn() },
} satisfies Meta<typeof SandboxPresets>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: "Connect to EHRbase Sandbox" }));
    await expect(args.onSelect).toHaveBeenCalledWith(
      expect.objectContaining({ id: "ehrbase_public" }),
    );
  },
};

export const Connecting: Story = {
  args: { busy: "ehrbase_public" },
};
