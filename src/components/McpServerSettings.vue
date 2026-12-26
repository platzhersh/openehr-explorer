<script setup lang="ts">
/**
 * Settings section for the optional local MCP server (OEH-189, ADR-0042).
 * The toggle and port are part of the Settings form (saved with its Save
 * button); `refreshKey` is bumped by the parent after a save so the live
 * status (running / port in use) and token are re-read from the backend.
 */
import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import ToggleSwitch from "./ToggleSwitch.vue";
import CopyButton from "./CopyButton.vue";
import {
  claudeCodeCommand,
  isValidMcpPort,
  mcpUrl,
  urlClientJson,
  DEFAULT_MCP_PORT,
} from "../lib/mcpConfig";

interface McpStatus {
  running: boolean;
  port: number | null;
  error: string | null;
  url: string | null;
}

const enabled = defineModel<boolean>("enabled", { required: true });
const port = defineModel<number>("port", { required: true });
const props = defineProps<{ refreshKey: number }>();

const status = ref<McpStatus | null>(null);
const token = ref<string | null>(null);
const tokenVisible = ref(false);
const regenerating = ref(false);
const error = ref<string | null>(null);

const portInvalid = computed(() => !isValidMcpPort(port.value));
const showConnection = computed(() => status.value?.running === true && token.value !== null);
const livePort = computed(() => status.value?.port ?? port.value);
const maskedToken = computed(() => (tokenVisible.value ? token.value : "•".repeat(24)));

// Bumped whenever the token changes. A slower earlier read must not overwrite
// a token that was regenerated while it was in flight.
let tokenEpoch = 0;

async function refresh() {
  error.value = null;
  const epoch = tokenEpoch;
  try {
    const next = await invoke<McpStatus>("get_mcp_status");
    const nextToken = next.running ? await invoke<string>("get_mcp_token") : null;
    status.value = next;
    if (epoch === tokenEpoch) token.value = nextToken;
  } catch (e) {
    error.value = String(e);
  }
}

async function regenerate() {
  regenerating.value = true;
  error.value = null;
  tokenEpoch++;
  try {
    token.value = await invoke<string>("regenerate_mcp_token");
    tokenEpoch++;
  } catch (e) {
    error.value = String(e);
  } finally {
    regenerating.value = false;
  }
}

watch(() => props.refreshKey, refresh, { immediate: true });
</script>

<template>
  <div class="settings-section">
    <h3>MCP Server</h3>
    <div class="section-divider"></div>

    <div class="form-group">
      <ToggleSwitch v-model="enabled" label="Enable local MCP server (read-only)" />
      <p class="form-help">
        Lets AI tools on this computer (Claude Code, Cursor, …) list EHRs, compositions and
        templates from your configured servers, run read-only AQL queries, look up terminology and
        browse version history. The server listens on
        <code>127.0.0.1</code> only and requires an access token. Nothing is written to your
        servers, and credentials are never shared.
      </p>
      <p class="form-help warning">
        Anything an AI tool reads this way, including patient data, is sent to that tool's model
        provider. Only enable this for servers whose data you may share.
      </p>
    </div>

    <div v-if="enabled" class="form-group">
      <label for="mcp-port">Port</label>
      <input
        id="mcp-port"
        v-model.number="port"
        type="number"
        min="1024"
        max="65535"
        class="input port-input"
        :aria-invalid="portInvalid"
      />
      <p v-if="portInvalid" class="form-help update-status error">
        Enter a port between 1024 and 65535 (default {{ DEFAULT_MCP_PORT }}).
      </p>
    </div>

    <p v-if="status?.error" class="form-help update-status error">{{ status.error }}</p>
    <p v-if="error" class="form-help update-status error">{{ error }}</p>

    <template v-if="showConnection && token">
      <p class="form-help update-status success">Running at <code>{{ status?.url }}</code></p>

      <fieldset class="form-group field-group">
        <legend class="field-label">Access token</legend>
        <div class="token-row">
          <code class="token">{{ maskedToken }}</code>
          <button type="button" class="btn btn-sm" @click="tokenVisible = !tokenVisible">
            {{ tokenVisible ? "Hide" : "Show" }}
          </button>
          <CopyButton :text="token" title="Copy token" variant="bordered" size="md" />
          <button type="button" class="btn btn-sm" :disabled="regenerating" @click="regenerate">
            Regenerate
          </button>
        </div>
        <p class="form-help">
          Regenerating disconnects every client using the old token. Changing the port also needs a
          new connection string.
        </p>
      </fieldset>

      <fieldset class="form-group field-group">
        <legend class="field-label">Claude Code</legend>
        <div class="snippet-row">
          <code class="snippet">{{ claudeCodeCommand(livePort, "YOUR_TOKEN") }}</code>
          <CopyButton
            :text="claudeCodeCommand(livePort, token)"
            title="Copy command (includes the token)"
            variant="bordered"
            size="md"
          />
        </div>
      </fieldset>

      <fieldset class="form-group field-group">
        <legend class="field-label">
          Cursor and other clients with <code>url</code> + <code>headers</code>
        </legend>
        <div class="snippet-row">
          <pre class="snippet">{{ urlClientJson(livePort, "YOUR_TOKEN") }}</pre>
          <CopyButton
            :text="urlClientJson(livePort, token)"
            title="Copy JSON (includes the token)"
            variant="bordered"
            size="md"
          />
        </div>
        <p class="form-help">Endpoint: {{ mcpUrl(livePort) }}</p>
      </fieldset>
    </template>
  </div>
</template>

<style scoped>
.port-input {
  width: 120px;
}
.token-row,
.snippet-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}
.token,
.snippet {
  flex: 1;
  min-width: 0;
  padding: 6px 8px;
  font-family: var(--font-mono, monospace);
  font-size: 12px;
  background: var(--color-bg, transparent);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  overflow-x: auto;
  white-space: pre;
  margin: 0;
}
.form-help.warning {
  color: var(--color-text-secondary);
}
.form-help {
  margin-top: 4px;
  font-size: 12px;
  color: var(--color-text-muted);
  line-height: 1.4;
}
.form-group {
  margin-bottom: 16px;
}
.field-group {
  border: 0;
  padding: 0;
  min-width: 0;
}
.form-group label:not(.toggle),
.field-label {
  display: block;
  padding: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--color-text-secondary);
  margin-bottom: 4px;
}
.update-status.success {
  color: var(--color-success);
  margin-bottom: 16px;
}
.update-status.error {
  color: var(--color-error);
}
.section-divider {
  height: 1px;
  background: var(--color-border);
  margin-bottom: 16px;
}
.settings-section h3 {
  font-size: 15px;
  font-weight: 600;
  margin-bottom: 8px;
}
</style>
