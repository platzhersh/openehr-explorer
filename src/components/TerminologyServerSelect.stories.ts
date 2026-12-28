import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { ref } from "vue";
import TerminologyServerSelect from "./TerminologyServerSelect.vue";
import { mockTauriStores } from "../lib/storybook-tauri";
import { resetTxServers } from "../composables/useTxServers";
import type { TxServer } from "../lib/txServers";

const mk = (
  name: string,
  url: string,
  code: string,
  registry_name: string,
  requires_auth = false,
): TxServer => ({
  name,
  url,
  fhir_version: "R4",
  registry_code: code,
  registry_name,
  access_info: requires_auth ? "This server requires an API Key" : "Open",
  requires_auth,
  authoritative: [],
});

const SERVERS: TxServer[] = [
  mk("tx.fhir.org", "https://tx.fhir.org/r4", "hl7", "HL7 Terminology Services"),
  mk(
    "HL7 Switzerland Terminology Server",
    "https://tx.fhir.ch/r4",
    "hl7-ch",
    "HL7 Switzerland Terminology Server",
  ),
  mk(
    "HL7 Europe Terminology Server",
    "https://tx.hl7europe.eu/r4",
    "hl7-eu",
    "HL7 Europe Terminology Services",
  ),
  mk(
    "AEHRC Server",
    "https://tx.ontoserver.csiro.au/fhir",
    "hl7-au",
    "HL7 Australia Terminology Services",
  ),
  mk(
    "Canada Infoway Server",
    "https://terminology.example.ca/r4",
    "hl7-ca",
    "HL7 Canada Terminology Services",
    true,
  ),
];

function render(opts: { list: boolean; initial: string | null; source?: string }) {
  return (args: object) => ({
    components: { TerminologyServerSelect },
    setup() {
      resetTxServers();
      mockTauriStores((cmd) => {
        if (cmd === "list_tx_servers") {
          if (!opts.list) throw new Error("offline");
          return { servers: SERVERS, source: opts.source ?? "network", fetched_at: 0 };
        }
        if (cmd === "test_tx_server") return "Reachable: Ontoserver, FHIR 4.0.1";
        return undefined;
      });
      const value = ref<string | null>(opts.initial);
      return { args, value };
    },
    template: `<div style="width:560px;min-height:420px;padding:16px"><TerminologyServerSelect v-bind="args" v-model="value" /></div>`,
  });
}

const meta: Meta<typeof TerminologyServerSelect> = {
  title: "Components/TerminologyServerSelect",
  component: TerminologyServerSelect,
  tags: ["autodocs"],
  args: { label: "Default terminology server URL", placeholder: "https://tx.fhir.ch/r4" },
};
export default meta;
type Story = StoryObj<typeof TerminologyServerSelect>;

export const Default: Story = { render: render({ list: true, initial: "https://tx.fhir.ch/r4" }) };
export const Empty: Story = { render: render({ list: true, initial: null }) };
export const BundledSnapshot: Story = {
  render: render({ list: true, initial: null, source: "bundled" }),
};
export const RegistryUnavailable: Story = {
  render: render({ list: false, initial: "https://my.tx.example/fhir" }),
};
