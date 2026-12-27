import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { createPinia, setActivePinia } from "pinia";
import { expect, userEvent, within } from "storybook/test";
import { SAMPLE_COMPOSITION } from "../lib/storybook-fixtures";
import SearchableJsonViewer from "./SearchableJsonViewer.vue";

const meta: Meta<typeof SearchableJsonViewer> = {
  title: "Components/SearchableJsonViewer",
  component: SearchableJsonViewer,
  tags: ["autodocs"],
  args: { value: SAMPLE_COMPOSITION, analyticsView: "storybook" },
  // The viewer tracks search usage, which reads the settings store.
  decorators: [
    () => ({
      setup() {
        setActivePinia(createPinia());
      },
      template: "<story />",
    }),
  ],
};

export default meta;
type Story = StoryObj<typeof SearchableJsonViewer>;

export const Default: Story = {};

export const Searching: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.keyboard("{Control>}f{/Control}");
    const input = await canvas.findByPlaceholderText("Search JSON...");
    await userEvent.type(input, "_type");
    await expect(await canvas.findByText(/^1 of \d+$/)).toBeVisible();
  },
};
