import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, userEvent, within } from "storybook/test";
import CompositionForm from "./CompositionForm.vue";
import { useServerStore } from "../stores/server";
import { mockTauriStores } from "../lib/storybook-tauri";

const meta: Meta<typeof CompositionForm> = {
  title: "Views/CompositionForm",
  component: CompositionForm,
  parameters: { layout: "fullscreen" },
};

export default meta;
type Story = StoryObj<typeof CompositionForm>;

// A coded field without `inputs` makes medblocks-ui's form generation fail.
const BROKEN_TEMPLATE = {
  templateId: "broken.v1",
  defaultLanguage: "en",
  languages: ["en"],
  tree: {
    id: "broken",
    name: "Broken",
    rmType: "COMPOSITION",
    aqlPath: "",
    min: 1,
    max: 1,
    children: [
      {
        id: "setting",
        name: "Setting",
        rmType: "DV_CODED_TEXT",
        aqlPath: "/setting",
        min: 0,
        max: 1,
      },
    ],
  },
};

/** The form library can't build this template: say so, and don't allow a submit. */
export const FormCannotBeGenerated: Story = {
  render: () => ({
    components: { CompositionForm },
    setup() {
      mockTauriStores(
        (cmd) => (cmd === "get_web_template" ? BROKEN_TEMPLATE : undefined),
        () => {
          useServerStore().activeServerId = "profile-1";
        },
      );
    },
    template: `<CompositionForm template-id="broken.v1" />`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(
      await canvas.findByText(/could not be generated/, {}, { timeout: 5000 }),
    ).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Create Composition" })).toBeDisabled();

    // The preview panel closes from its own header.
    await userEvent.click(canvas.getByRole("button", { name: "Show FLAT Preview" }));
    await userEvent.click(canvas.getByRole("button", { name: "Close FLAT preview" }));
    await expect(canvas.queryByText("FLAT JSON Preview")).toBeNull();
  },
};
