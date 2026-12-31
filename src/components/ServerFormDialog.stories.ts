import { nextTick, onMounted, ref } from "vue";
import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, userEvent, within } from "storybook/test";
import ServerFormDialog from "./ServerFormDialog.vue";
import type { ServerProfile } from "../stores/server";
import { mockTauriStores } from "../lib/storybook-tauri";

const CADASTO_PROFILE: ServerProfile = {
  id: "profile-cadasto",
  name: "Cadasto (production)",
  base_url: "https://cdr.example.com",
  server_type: "generic",
  auth_method: { type: "none" },
  admin_auth_method: null,
  terminology_url: null,
  api_path_prefix: "/openehr/v1",
  credential_backend: "encrypted_file",
  is_default: false,
};

const API_ROOT_PROFILE: ServerProfile = {
  ...CADASTO_PROFILE,
  id: "profile-api-root",
  name: "API root in Base URL",
  base_url: "https://cdr.example.com/openehr/v1",
  api_path_prefix: "",
};

function render(profile: ServerProfile | null, extraInvoke?: (cmd: string) => unknown) {
  return () => ({
    components: { ServerFormDialog },
    setup() {
      mockTauriStores((cmd) => {
        const extra = extraInvoke?.(cmd);
        if (extra !== undefined) return extra;
        if (cmd === "get_credential_backend") return "encrypted_file";
        if (cmd === "test_unsaved_connection") return "Connected successfully (HTTP 200)";
      });
      // The dialog (re)initialises its form when `open` flips false → true, so
      // mount it closed and open it on the next tick, as the app does.
      const open = ref(false);
      onMounted(async () => {
        await nextTick();
        open.value = true;
      });
      return { profile, open };
    },
    template: `<ServerFormDialog :open="open" :profile="profile" @close="open = false" />`,
  });
}

const meta: Meta<typeof ServerFormDialog> = {
  title: "Components/ServerFormDialog",
  component: ServerFormDialog,
  tags: ["autodocs"],
  parameters: {
    layout: "fullscreen",
    docs: {
      description: {
        component:
          "Create/edit dialog for a server profile. The optional **API Path Prefix** controls where the openEHR REST API lives relative to the Base URL (default `/rest/openehr/v1`), with a live preview of the resulting request URL.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof ServerFormDialog>;

/** Pick a server type from the (initially empty) Server Type dropdown. */
async function chooseServerType(canvas: ReturnType<typeof within>, label: string) {
  await userEvent.click(await canvas.findByLabelText("Server Type"));
  await userEvent.click(await canvas.findByText(label, { selector: "li .type-option-label" }));
}

export const NewProfileAdvancedCollapsed: Story = {
  render: render(null),
  parameters: {
    docs: {
      description: {
        story:
          "Default state: the API Path Prefix lives under a collapsed **Advanced settings** disclosure.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const toggle = await canvas.findByRole("button", { name: /advanced settings/i });
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    await expect(canvas.queryByTestId("api-root-preview")).toBeNull();
    // The collapsed row summarizes the current prefix.
    await expect(toggle).toHaveTextContent("/rest/openehr/v1 (default)");
  },
};

export const EscapeClosesDialog: Story = {
  render: render(null),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    // Escape inside the dialog closes it (keyboard counterpart of the overlay click).
    await userEvent.click(await canvas.findByLabelText("Name"));
    await userEvent.keyboard("{Escape}");
    await expect(canvas.queryByText("Add Server Profile")).toBeNull();
  },
};

export const NewProfileAdvancedExpanded: Story = {
  render: render(null),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: /advanced settings/i }));
    await expect(await canvas.findByTestId("api-root-preview")).toHaveTextContent(
      "http://localhost:8080/ehrbase/rest/openehr/v1/ehr",
    );
  },
};

export const CustomPrefixForCadasto: Story = {
  render: render(CADASTO_PROFILE),
  parameters: {
    docs: {
      description: {
        story:
          "A Generic profile for a CDR that serves the API at `<server>/openehr/v1` — no `/rest/` segment. Advanced settings starts collapsed even though the profile overrides the default prefix.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const toggle = await canvas.findByRole("button", { name: /advanced settings/i });
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    // A custom prefix is visible on the collapsed row without opening it.
    await expect(toggle).toHaveTextContent("/openehr/v1");
  },
};

export const CustomPrefixExpanded: Story = {
  render: render(CADASTO_PROFILE),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: /advanced settings/i }));
    await expect(await canvas.findByTestId("api-root-preview")).toHaveTextContent(
      "https://cdr.example.com/openehr/v1/ehr",
    );
  },
};

export const PreviewFollowsInput: Story = {
  render: render(null),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: /advanced settings/i }));
    const prefix = await canvas.findByLabelText("API Path Prefix (optional)");
    await userEvent.type(prefix, "openehr/v1");
    await expect(canvas.getByTestId("api-root-preview")).toHaveTextContent(
      "http://localhost:8080/ehrbase/openehr/v1/ehr",
    );
    await userEvent.clear(prefix);
    await userEvent.type(prefix, "/");
    await expect(canvas.getByTestId("api-root-preview")).toHaveTextContent(
      "http://localhost:8080/ehrbase/ehr",
    );
  },
};

export const EmptyPrefixShownAsSlash: Story = {
  render: render(API_ROOT_PROFILE),
  parameters: {
    docs: {
      description: {
        story:
          "A saved empty prefix (the Base URL already is the API root) is shown as `/`, not as the blank default state, so re-saving the profile doesn't reset it.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: /advanced settings/i }));
    await expect(await canvas.findByLabelText("API Path Prefix (optional)")).toHaveValue("/");
    await expect(canvas.getByTestId("api-root-preview")).toHaveTextContent(
      "https://cdr.example.com/openehr/v1/ehr",
    );
  },
};

export const SaveFailedConfigDirError: Story = {
  render: render(null, (cmd) => {
    if (cmd === "get_config_dir") return String.raw`C:\Users\user\AppData\Roaming\openehr-explorer`;
    if (cmd === "save_server_profile") {
      // Mirrors the backend message on a Windows (German locale) Store install
      // where the config directory could not be written.
      throw new Error(
        String.raw`cannot write C:\Users\user\AppData\Roaming\openehr-explorer\profiles.json: ` +
          "Das System kann den angegebenen Pfad nicht finden. (os error 3)",
      );
    }
  }),
  parameters: {
    docs: {
      description: {
        story:
          "Saving fails because the config directory is unwritable. The error names the exact path and the OS error code instead of a bare 'path not found'.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText("Name"), "Local EHRBase");
    await chooseServerType(canvas, "EHRBase");
    await userEvent.click(canvas.getByRole("button", { name: "Save" }));
    const error = await canvas.findByText(/Save failed:/);
    await expect(error).toHaveTextContent("cannot write");
    await expect(error).toHaveTextContent("profiles.json");
    await expect(error).toHaveTextContent("(os error 3)");
    // The dialog tells the user which folder to create by hand.
    await expect(await canvas.findByTestId("save-failure-hint")).toHaveTextContent(
      String.raw`AppData\Roaming\openehr-explorer`,
    );
  },
};

export const SaveFailedKeyMismatchHasNoFolderHint: Story = {
  render: render(null, (cmd) => {
    if (cmd === "get_config_dir") return String.raw`C:\Users\user\AppData\Roaming\openehr-explorer`;
    if (cmd === "save_server_profile") {
      throw new Error(
        String.raw`encryption key file C:\Users\user\AppData\Roaming\openehr-explorer\.key differs from the loaded key; restart the app`,
      );
    }
  }),
  parameters: {
    docs: {
      description: {
        story:
          "A key mismatch needs an app restart, so the 'create this folder' hint must not appear.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText("Name"), "Local EHRBase");
    await chooseServerType(canvas, "EHRBase");
    await userEvent.click(canvas.getByRole("button", { name: "Save" }));
    await expect(await canvas.findByText(/restart the app/)).toBeVisible();
    await expect(canvas.queryByTestId("save-failure-hint")).toBeNull();
  },
};

export const AutoDetectFerroEhr: Story = {
  render: render(null, (cmd) => {
    if (cmd === "detect_server_type") {
      return {
        server_type: "ferro_ehr",
        confidence: "high",
        evidence: "/rest/status reports server_version and openehr_rest_api_version",
        version: "0.4.1",
      };
    }
  }),
  parameters: {
    docs: {
      description: {
        story:
          "**Auto-detect** probes the server and fills in Server Type, showing the evidence and confidence.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByTestId("detect-server-type"));
    const result = await canvas.findByTestId("detect-result");
    await expect(result).toHaveTextContent("Detected FerroEHR 0.4.1 (high confidence)");
    await expect(await canvas.findByLabelText("Server Type")).toHaveTextContent("FerroEHR");
  },
};

export const AutoDetectLowConfidenceGeneric: Story = {
  render: render(null, (cmd) => {
    if (cmd === "detect_server_type") {
      return {
        server_type: "generic",
        confidence: "low",
        evidence: "openEHR REST API answered (HTTP 401) but no vendor matched",
        version: null,
      };
    }
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByTestId("detect-server-type"));
    const result = await canvas.findByTestId("detect-result");
    await expect(result).toHaveTextContent("low confidence");
    await expect(result).toHaveTextContent("Pick the type manually");
  },
};

export const AutoDetectUnreachable: Story = {
  render: render(null, (cmd) => {
    if (cmd === "detect_server_type") {
      throw new Error("Could not reach the server: connection refused");
    }
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByTestId("detect-server-type"));
    await expect(await canvas.findByTestId("detect-error")).toHaveTextContent(
      "Could not reach the server",
    );
  },
};

export const NewProfileHasNoServerTypePreselected: Story = {
  render: render(null),
  parameters: {
    docs: {
      description: {
        story:
          "A new profile starts with **no** server type: the user must pick one or use Auto-detect before saving.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const select = await canvas.findByLabelText("Server Type");
    await expect(select).toHaveTextContent("Select a server type");
    await userEvent.type(await canvas.findByLabelText("Name"), "My CDR");
    await userEvent.click(await canvas.findByRole("button", { name: /^save$/i }));
    await expect(await canvas.findByTestId("server-type-error")).toHaveTextContent(
      "Select a server type",
    );
  },
};
