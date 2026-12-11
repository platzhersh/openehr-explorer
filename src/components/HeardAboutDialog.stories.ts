import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import HeardAboutDialog from "./HeardAboutDialog.vue";

const meta: Meta<typeof HeardAboutDialog> = {
  title: "Components/HeardAboutDialog",
  component: HeardAboutDialog,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "One-time, skippable attribution question shown after the user opted in to analytics. Free text is only offered for 'Somewhere else'.",
      },
    },
  },
  args: { onSubmit: fn(), onSkip: fn() },
};

export default meta;
type Story = StoryObj<typeof HeardAboutDialog>;

export const Default: Story = {};

export const OtherShowsTextBox: Story = {
  play: async () => {
    const body = within(document.body);
    await userEvent.click(await body.findByLabelText("Somewhere else"));
    await expect(await body.findByLabelText(/Where\?/)).toBeInTheDocument();
  },
};
