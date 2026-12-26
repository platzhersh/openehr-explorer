import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, userEvent, within } from "storybook/test";
import { vListKeyboard } from "./listKeyboard";

const meta: Meta = {
  title: "Directives/ListKeyboard",
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "`v-list-keyboard`: ↑/↓/Home/End move focus between the rows marked `data-list-item`. Tab keeps working as before, including through each row's extra buttons.",
      },
    },
  },
  render: () => ({
    directives: { listKeyboard: vListKeyboard },
    template: `
      <div v-list-keyboard style="display: flex; flex-direction: column; gap: 4px; width: 280px">
        <div v-for="name in ['EHR one', 'EHR two', 'EHR three']" :key="name" style="display: flex; gap: 8px">
          <button type="button" class="btn" data-list-item>{{ name }}</button>
          <button type="button" class="btn btn-sm">Copy</button>
        </div>
      </div>`,
  }),
};

export default meta;
type Story = StoryObj;

export const ArrowKeys: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const one = await canvas.findByRole("button", { name: "EHR one" });
    const two = canvas.getByRole("button", { name: "EHR two" });
    const three = canvas.getByRole("button", { name: "EHR three" });

    one.focus();
    await userEvent.keyboard("{ArrowDown}");
    await expect(two).toHaveFocus();
    await userEvent.keyboard("{End}");
    await expect(three).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    await expect(three).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    await expect(two).toHaveFocus();
    await userEvent.keyboard("{Home}");
    await expect(one).toHaveFocus();

    // The extra per-row button keeps its normal place in the Tab order and ignores the arrows.
    await userEvent.tab();
    await expect(canvas.getAllByRole("button", { name: "Copy" })[0]).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    await expect(canvas.getAllByRole("button", { name: "Copy" })[0]).toHaveFocus();
  },
};
