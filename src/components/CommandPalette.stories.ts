import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import { createPinia, setActivePinia } from "pinia";
import { onUnmounted } from "vue";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import CommandPalette from "./CommandPalette.vue";
import { useServerStore, type ServerProfile } from "../stores/server";
import { clearRecent, recordRecent } from "../composables/useRecentItems";

const profile = (id: string, name: string, base_url: string): ServerProfile =>
  ({
    id,
    name,
    base_url,
    server_type: "ehrbase",
    auth_method: { type: "none" },
    is_default: false,
  }) as ServerProfile;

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
  // The palette reads the server and query stores: give it a fresh Pinia with two profiles.
  decorators: [
    () => ({
      setup() {
        setActivePinia(createPinia());
        mockIPC(() => null);
        onUnmounted(() => clearMocks());
        const servers = useServerStore();
        servers.profiles = [
          profile("p1", "Local EHRBase", "http://localhost:8080/ehrbase"),
          profile("p2", "Sandbox", "https://sandbox.ehrbase.org"),
        ];
        servers.activeServerId = "p1";
      },
      template: "<story />",
    }),
  ],
};

export default meta;
type Story = StoryObj<typeof CommandPalette>;

export const Default: Story = {};

/** The search input is the palette's only control: it gets no focus ring of its own. */
export const InputHasNoFocusRing: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const input = await body.findByRole("textbox");
    await expect(input).toHaveFocus();
    await expect(getComputedStyle(input).outlineStyle).toBe("none");
  },
};

export const FilterByTyping: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    await userEvent.type(await body.findByRole("textbox"), "aql");
    const options = await body.findAllByRole("button");
    await expect(options[0]).toHaveTextContent("Go to AQL Runner");
  },
};

export const PromptsForSearchTerm: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    await userEvent.type(await body.findByRole("textbox"), "search");
    await userEvent.keyboard("{Enter}");
    await expect(await body.findByPlaceholderText(/subject:ID/)).toBeInTheDocument();
  },
};

export const SwitchServerList: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    await userEvent.type(await body.findByRole("textbox"), "switch");
    await userEvent.keyboard("{Enter}");
    await expect(await body.findByText("Sandbox")).toBeInTheDocument();
    await expect(await body.findByText("Local EHRBase")).toBeInTheDocument();
    await expect(await body.findByText(/· active$/)).toBeInTheDocument();
  },
};

/** With no templates on the server, "New composition" offers to upload one. */
export const NewCompositionWithoutTemplates: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    mockIPC((cmd) => (cmd === "list_templates" ? [] : null));
    await userEvent.type(await body.findByRole("textbox"), "new composition");
    await userEvent.keyboard("{Enter}");
    await expect(
      await body.findByRole("button", { name: /Upload a template/ }),
    ).toBeInTheDocument();
  },
};

/** The latest EHRs and templates opened on this server lead the empty list. */
export const RecentItems: Story = {
  decorators: [
    () => ({
      setup() {
        clearRecent();
        recordRecent("p1", { kind: "template", id: "Vital Signs" });
        recordRecent("p1", { kind: "ehr", id: "7f3a0c1e-0000-4000-8000-000000000001" });
        // Another server's history must not show here.
        recordRecent("p2", { kind: "ehr", id: "other-server-ehr" });
        onUnmounted(() => clearRecent());
      },
      template: "<story />",
    }),
  ],
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const options = await body.findAllByRole("button");
    await expect(options[0]).toHaveTextContent("Recent EHR: 7f3a0c1e-0000-4000-8000-000000000001");
    await expect(options[1]).toHaveTextContent("Recent template: Vital Signs");
    await expect(body.queryByText(/other-server-ehr/)).toBeNull();
  },
};

/** Recent items stay searchable, and the link commands are findable. */
export const FindLinkCommands: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    await userEvent.type(await body.findByRole("textbox"), "github");
    const options = await body.findAllByRole("button");
    await expect(options[0]).toHaveTextContent("Open GitHub repository");
  },
};
