import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import CommandPaletteButton from "./CommandPaletteButton.vue";

const meta: Meta<typeof CommandPaletteButton> = {
  title: "Components/CommandPaletteButton",
  component: CommandPaletteButton,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Sidebar button that opens the command palette and advertises its Ctrl/Cmd+K shortcut.",
      },
    },
  },
  args: { onOpen: fn() },
  decorators: [
    () => ({
      template: '<div style="width: 240px; background: var(--color-bg-secondary)"><story /></div>',
    }),
  ],
};

export default meta;
type Story = StoryObj<typeof CommandPaletteButton>;

export const Default: Story = {
  play: async ({ canvasElement, args }) => {
    await userEvent.click(await within(canvasElement).findByRole("button"));
    await expect(args.onOpen).toHaveBeenCalled();
  },
};
