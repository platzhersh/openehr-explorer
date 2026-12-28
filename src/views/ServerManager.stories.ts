import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, userEvent, within } from "storybook/test";
import ServerManager from "./ServerManager.vue";
import type { ServerProfile, ServerVersionInfo } from "../stores/server";
import { mockTauriStores } from "../lib/storybook-tauri";
import { SAMPLE_EHRBASE_PROFILE, SAMPLE_EHRBASE_VERSION } from "../lib/storybook-fixtures";

const EHRBASE_PROFILE = SAMPLE_EHRBASE_PROFILE;

const FERRO_PROFILE: ServerProfile = {
  id: "profile-ferro",
  name: "FerroEHR",
  base_url: "http://localhost:8080/ferroehr",
  server_type: "ferro_ehr",
  auth_method: { type: "basic", username: "ferro-user", has_password: true },
  admin_auth_method: null,
  terminology_url: null,
  credential_backend: "encrypted_file",
  is_default: false,
};

const INSECURE_PROFILE: ServerProfile = {
  id: "profile-insecure",
  name: "Remote Demo Server",
  base_url: "http://ehrbase.hospital-demo.example.com",
  server_type: "ehrbase",
  auth_method: { type: "none" },
  admin_auth_method: null,
  terminology_url: null,
  credential_backend: "os_keychain",
  is_default: true,
};

const CUSTOM_PREFIX_PROFILE: ServerProfile = {
  id: "profile-custom-prefix",
  name: "Generic CDR (custom API path)",
  base_url: "https://cdr.example.com",
  server_type: "generic",
  auth_method: { type: "none" },
  admin_auth_method: null,
  terminology_url: null,
  api_path_prefix: "/openehr/v1",
  credential_backend: "encrypted_file",
  is_default: false,
};

// Keyed by profile id so the mocked get_server_version handler can return
// the right version per card (ServerManager fetches one per profile on mount).
const VERSION_BY_PROFILE: Record<string, ServerVersionInfo> = {
  [EHRBASE_PROFILE.id]: SAMPLE_EHRBASE_VERSION,
  [FERRO_PROFILE.id]: {
    server_version: "4.0.6-rc1",
    ehrbase_version: null,
    sdk_version: null,
    archie_version: null,
    jvm_version: null,
    os_version: null,
    postgres_version: null,
  },
};

// URLs the mocked opener plugin was asked to open (see CustomApiPathPrefix).
const OPENED_URLS: string[] = [];

interface StoryState {
  profiles?: ServerProfile[];
  /** `test_server_connection` rejects instead of resolving, for the play-function stories. */
  testConnectionFails?: boolean;
}

// ServerManager.vue loads everything itself in onMounted (list_server_profiles,
// then get_server_version per profile) rather than reading from props, so
// each story mocks the Tauri IPC boundary instead of pre-seeding the store
// directly (which loadProfiles() would just overwrite on mount anyway).
function withStores(state: StoryState = {}) {
  const profiles = state.profiles ?? [];
  return () => ({
    components: { ServerManager },
    setup() {
      mockTauriStores((cmd, payload) => {
        if (cmd === "list_server_profiles") return profiles;
        if (cmd === "get_server_version") {
          const profileId = (payload as { profileId?: string } | undefined)?.profileId;
          return profileId ? (VERSION_BY_PROFILE[profileId] ?? null) : null;
        }
        if (cmd === "plugin:opener|open_url") {
          OPENED_URLS.push(String((payload as { url?: string } | undefined)?.url));
          return;
        }
        if (cmd === "test_server_connection") {
          if (state.testConnectionFails) {
            throw new Error("Connection failed: 401 Unauthorized");
          }
          return "Connected successfully (HTTP 200)";
        }
      });

      return {};
    },
    template: `<ServerManager />`,
  });
}

const meta: Meta<typeof ServerManager> = {
  title: "Views/ServerManager",
  component: ServerManager,
  tags: ["autodocs"],
  parameters: {
    layout: "fullscreen",
    docs: {
      description: {
        component:
          "The Server Manager (/servers) — create, edit, test, and delete server profiles for EHRBase, Better Platform, FerroEHR, or any generic openEHR REST server. Version detection runs automatically for every profile on mount.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof ServerManager>;

export const Populated: Story = {
  render: withStores({ profiles: [EHRBASE_PROFILE, FERRO_PROFILE] }),
  parameters: {
    docs: {
      description: {
        story:
          "Two connected profiles. EhrBase Sandkiste is the default (and becomes active automatically); FerroEHR is not.",
      },
    },
  },
};

export const CredentialsUnavailable: Story = {
  render: withStores({
    profiles: [
      EHRBASE_PROFILE,
      {
        ...FERRO_PROFILE,
        credential_backend: "os_keychain",
        auth_method: { type: "basic", username: "ferro-user", has_password: false },
        credentials_unavailable: true,
      },
    ],
  }),
  parameters: {
    docs: {
      description: {
        story:
          "A saved secret could not be read (e.g. macOS keychain access denied or cancelled). The server is still listed, with a warning badge, so the user can allow access or re-enter the password.",
      },
    },
  },
};

export const Empty: Story = {
  render: withStores({ profiles: [] }),
  parameters: {
    docs: {
      description: {
        story:
          "No server profiles configured yet. The empty state links to the sandbox section of the docs so new users can try the app without their own CDR.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const link = await canvas.findByRole("link", { name: "Setting Up a Sandbox" });
    await expect(link).toHaveAttribute("href", "https://openehr-explorer.dev/docs.html#sandbox");
    OPENED_URLS.length = 0;
    await userEvent.click(link);
    await expect(OPENED_URLS).toEqual(["https://openehr-explorer.dev/docs.html#sandbox"]);
  },
};

export const InsecureHttpWarning: Story = {
  render: withStores({ profiles: [INSECURE_PROFILE] }),
  parameters: {
    docs: {
      description: {
        story:
          "A profile using plain HTTP against a non-local host shows the HTTP warning badge — credentials for this profile would be sent unencrypted.",
      },
    },
  },
};

export const DeleteAsksFirst: Story = {
  render: withStores({ profiles: [EHRBASE_PROFILE] }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const body = within(document.body);
    await userEvent.click(await canvas.findByRole("button", { name: "Delete server profile" }));
    const dialog = await body.findByRole("alertdialog", { name: "Delete server profile?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await expect(body.queryByRole("alertdialog")).toBeNull();
    await expect(canvas.getByText(EHRBASE_PROFILE.name)).toBeVisible();
  },
};

export const TestConnectionSucceeded: Story = {
  render: withStores({ profiles: [EHRBASE_PROFILE, FERRO_PROFILE] }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const testButtons = await canvas.findAllByRole("button", { name: "Test" });
    await userEvent.click(testButtons[0]);
    await expect(await canvas.findByText(/Connected successfully/i)).toBeInTheDocument();
  },
  parameters: {
    docs: {
      description: {
        story: 'Clicks "Test" on the first profile card and shows the resulting success message.',
      },
    },
  },
};

export const TestConnectionFailed: Story = {
  render: withStores({ profiles: [EHRBASE_PROFILE, FERRO_PROFILE], testConnectionFails: true }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const testButtons = await canvas.findAllByRole("button", { name: "Test" });
    await userEvent.click(testButtons[0]);
    await expect(await canvas.findByText(/401 Unauthorized/i)).toBeInTheDocument();
  },
  parameters: {
    docs: {
      description: {
        story: 'Clicks "Test" on the first profile card and shows the resulting error message.',
      },
    },
  },
};

export const CustomApiPathPrefix: Story = {
  render: withStores({ profiles: [EHRBASE_PROFILE, CUSTOM_PREFIX_PROFILE] }),
  parameters: {
    docs: {
      description: {
        story:
          "A profile that overrides the API path prefix shows it as a badge on its card; profiles using the default `/rest/openehr/v1` show nothing.",
      },
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const badge = await canvas.findByText("/openehr/v1");
    await expect(canvas.queryByText("/rest/openehr/v1")).toBeNull();
    // The badge is a link to the full API root; clicking opens it in the system browser.
    await expect(badge).toHaveAttribute("href", "https://cdr.example.com/openehr/v1");
    OPENED_URLS.length = 0;
    await userEvent.click(badge);
    await expect(OPENED_URLS).toEqual(["https://cdr.example.com/openehr/v1"]);
  },
};
