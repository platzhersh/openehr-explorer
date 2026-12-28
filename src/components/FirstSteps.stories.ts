import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import FirstSteps from "./FirstSteps.vue";

const meta: Meta<typeof FirstSteps> = {
  title: "Components/FirstSteps",
  component: FirstSteps,
  tags: ["autodocs"],
  args: {
    serverName: "Local EHRBase",
    ehrCount: 0,
    templateCount: 0,
    onCreateEhr: fn(),
    onUploadTemplate: fn(),
    onNewComposition: fn(),
  },
};

export default meta;
type Story = StoryObj<typeof FirstSteps>;

export const EmptyServer: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: "Create EHR" }));
    await expect(args.onCreateEhr).toHaveBeenCalled();
    await expect(canvas.queryByRole("button", { name: "New composition" })).toBeNull();
  },
};

export const ReadyToCompose: Story = {
  args: { ehrCount: 1, templateCount: 2 },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: "New composition" }));
    await expect(args.onNewComposition).toHaveBeenCalled();
    await expect(canvas.queryByRole("button", { name: "Create EHR" })).toBeNull();
  },
};
