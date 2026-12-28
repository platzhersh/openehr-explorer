import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, userEvent, waitFor, within } from "storybook/test";
import ReadableTime from "./ReadableTime.vue";

const meta: Meta<typeof ReadableTime> = {
  component: ReadableTime,
  args: { value: "2026-08-27T09:15:42.123Z" },
};

export default meta;
type Story = StoryObj<typeof ReadableTime>;

export const DateTime: Story = {
  play: async ({ canvasElement }) => {
    const trigger = within(canvasElement).getByRole("button");
    await expect(trigger).not.toHaveTextContent("2026-08-27T");
    await userEvent.click(trigger);
    const tooltip = await within(document.body).findByText("2026-08-27T09:15:42.123Z");
    await waitFor(() => expect(tooltip).toBeVisible());
  },
};

export const Plain: Story = { args: { plain: true } };
export const WithSeconds: Story = { args: { seconds: true } };
export const DateOnly: Story = { args: { value: "2026-08-27" } };
export const PartialDate: Story = { args: { value: "2026-08" } };
