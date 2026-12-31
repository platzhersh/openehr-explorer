import { onUnmounted } from "vue";
import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import { createPinia, setActivePinia } from "pinia";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import TerminologyDescribeModal from "./TerminologyDescribeModal.vue";

const DESCRIPTION = {
  system: "http://snomed.info/sct",
  code: "386725007",
  display: "Body temperature",
  designations: ["Temperature", "Body temp"],
  properties: [{ code: "inactive", value: "false" }],
};

function mockLookup(handler: () => unknown) {
  setActivePinia(createPinia());
  mockIPC((cmd) => {
    if (cmd === "describe_code") return handler();
    return null;
  });
  onUnmounted(() => clearMocks());
}

const meta: Meta<typeof TerminologyDescribeModal> = {
  title: "Components/TerminologyDescribeModal",
  component: TerminologyDescribeModal,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Lightweight `CodeSystem/$lookup` popup opened from a template's Bound Concepts panel, so users can check a code's meaning without leaving the template view. 'Open in Terminology Browser' hands off to the full view.",
      },
    },
  },
  args: {
    open: true,
    serverId: "story-server",
    system: "SNOMED-CT",
    code: "386725007",
    fromTemplate: "uebung_openehr_v1",
    onClose: fn(),
    onOpenInBrowser: fn(),
  },
  render: (args) => ({
    components: { TerminologyDescribeModal },
    setup() {
      mockLookup(() => DESCRIPTION);
      return { args };
    },
    template: `<TerminologyDescribeModal v-bind="args" @close="args.onClose" @open-in-browser="args.onOpenInBrowser" />`,
  }),
};

export default meta;
type Story = StoryObj<typeof TerminologyDescribeModal>;

/** The code resolves to its preferred term, designations and properties. */
export const Default: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText("Body temperature")).toBeVisible();
    await expect(canvas.getByText("Body temp")).toBeVisible();
    await expect(canvas.getByText("inactive")).toBeVisible();
  },
};

/** The terminology server fails — the error is shown inline in the modal. */
export const LookupFailed: Story = {
  render: (args) => ({
    components: { TerminologyDescribeModal },
    setup() {
      mockLookup(() => {
        throw new Error("terminology server unreachable");
      });
      return { args };
    },
    template: `<TerminologyDescribeModal v-bind="args" @close="args.onClose" />`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText(/unreachable/i)).toBeVisible();
  },
};

/** openEHR's own terminologies have nothing to look up: explain, and never call the server. */
export const InternalTerminology: Story = {
  args: { system: "openehr", code: "433" },
  render: (args) => ({
    components: { TerminologyDescribeModal },
    setup() {
      mockLookup(() => {
        throw new Error("describe_code must not be called for an internal terminology");
      });
      return { args };
    },
    template: `<TerminologyDescribeModal v-bind="args" @close="args.onClose" />`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText(/internal openEHR terminology/i)).toBeVisible();
    await expect(canvas.queryByText(/must not be called/i)).toBeNull();
    await expect(canvas.queryByText(/open in terminology browser/i)).toBeNull();
  },
};

/** Closing leaves the user exactly where they were — it only emits `close`. */
export const CloseButtonCloses: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await canvas.findByText("Body temperature");
    await userEvent.click(canvas.getByRole("button", { name: /^close$/i }));
    await expect(args.onClose).toHaveBeenCalled();
  },
};

/** A parent/child code in the properties table can be followed, and Back returns. */
export const FollowParentCode: Story = {
  render: (args) => ({
    components: { TerminologyDescribeModal },
    setup() {
      mockLookup(() => ({
        ...DESCRIPTION,
        properties: [
          { code: "inactive", value: "false" },
          { code: "parent", value: "75367002" },
        ],
      }));
      return { args };
    },
    template: `<TerminologyDescribeModal v-bind="args" @close="args.onClose" />`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await canvas.findByText("Body temperature");
    // Only the code-valued row gets a lookup button, not `inactive: false`.
    await expect(canvas.getAllByRole("button", { name: /^look up/i })).toHaveLength(1);
    await userEvent.click(canvas.getByRole("button", { name: /look up parent 75367002/i }));
    await expect(await canvas.findByText("75367002", { selector: ".term-code" })).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: /back/i }));
    await expect(await canvas.findByText("386725007", { selector: ".term-code" })).toBeVisible();
  },
};
