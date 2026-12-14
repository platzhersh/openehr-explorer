import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import CommandPalette from "./CommandPalette.vue";

const meta: Meta<typeof CommandPalette> = {
  title: "Components/CommandPalette",
  component: CommandPalette,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Ctrl/Cmd+K quick actions. Type to filter, ↑/↓ to move, Enter to run; commands such as “Search EHRs” then prompt for a value.",
      },
    },
  },
  args: { onClose: fn() },
};

export default meta;
type Story = StoryObj<typeof CommandPalette>;

export const Default: Story = {};

export const FilterByTyping: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    await userEvent.type(await body.findByRole("combobox"), "aql");
    const options = await body.findAllByRole("option");
    await expect(options[0]).toHaveTextContent("Go to AQL Runner");
  },
};

export const PromptsForSearchTerm: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    await userEvent.type(await body.findByRole("combobox"), "search");
    await userEvent.keyboard("{Enter}");
    await expect(await body.findByPlaceholderText(/subject:ID/)).toBeInTheDocument();
  },
};
