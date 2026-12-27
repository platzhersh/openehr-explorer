import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, within } from "storybook/test";
import EmptyState from "./EmptyState.vue";

const meta: Meta<typeof EmptyState> = {
  title: "Components/EmptyState",
  component: EmptyState,
  tags: ["autodocs"],
};

export default meta;
type Story = StoryObj<typeof EmptyState>;

export const FirstEntry: Story = {
  render: () => ({
    components: { EmptyState },
    template: `
      <EmptyState title="No compositions yet"
        description="Compositions are the clinical documents in this EHR.">
        <template #actions><button type="button" class="btn btn-primary">New composition</button></template>
      </EmptyState>`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByRole("button", { name: "New composition" })).toBeVisible();
  },
};

export const Quiet: Story = {
  args: { quiet: true, title: "Select an EHR" },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText("Select an EHR")).toBeVisible();
    await expect(canvas.queryByRole("heading")).toBeNull();
  },
};
