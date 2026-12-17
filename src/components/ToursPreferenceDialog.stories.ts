import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import ToursPreferenceDialog from "./ToursPreferenceDialog.vue";

const meta: Meta<typeof ToursPreferenceDialog> = {
  title: "Components/ToursPreferenceDialog",
  component: ToursPreferenceDialog,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "One-time question shown before the first tour would auto-start. Names Settings → Product Tours as the place to change the answer.",
      },
    },
  },
  args: { onAccept: fn(), onDecline: fn(), onRetry: fn(), onContinue: fn() },
};

export default meta;
type Story = StoryObj<typeof ToursPreferenceDialog>;

export const Default: Story = {};

export const Decline: Story = {
  play: async ({ args }) => {
    const body = within(document.body);
    await userEvent.click(await body.findByRole("button", { name: "No thanks" }));
    await expect(args.onDecline).toHaveBeenCalled();
  },
};

export const SaveFailed: Story = {
  args: {
    failure: { enabled: false, dir: String.raw`C:\Users\me\AppData\Roaming\openehr-explorer` },
  },
  play: async ({ args }) => {
    const body = within(document.body);
    await expect(await body.findByTestId("tours-save-failure")).toBeInTheDocument();
    await userEvent.click(await body.findByRole("button", { name: "Continue without saving" }));
    await expect(args.onContinue).toHaveBeenCalled();
  },
};
