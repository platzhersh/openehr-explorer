<script setup lang="ts">
import { computed } from "vue";
import { useServerStore } from "../stores/server";
import { useAnalytics } from "../composables/useAnalytics";
import ServerIcon from "./ServerIcon.vue";
import ServerTypeBadge from "./ServerTypeBadge.vue";
import SearchableSelect, { type SearchableSelectOption } from "./SearchableSelect.vue";

defineProps<{ collapsed?: boolean }>();
defineEmits<{ expand: [] }>();

const serverStore = useServerStore();
const analytics = useAnalytics();

function switchServer(id: string | null) {
  if (!id || id === serverStore.activeServerId) return;
  serverStore.setActiveServer(id);
  // Server type only — never the profile name or URL.
  const serverType = serverStore.profiles.find((p) => p.id === id)?.server_type;
  if (serverType) void analytics.track("server_switched", { server_type: serverType });
}

// Options for the server picker: one per profile, with a connected profile's
// name suffixed "[ok]" the same way the old native <select> showed it.
function serverTypeOf(id: string | null) {
  return serverStore.profiles.find((p) => p.id === id)?.server_type;
}

const serverOptions = computed<SearchableSelectOption[]>(() =>
  serverStore.profiles.map((profile) => ({
    value: profile.id,
    label: profile.name + (serverStore.connectionStatus[profile.id] === "connected" ? " [ok]" : ""),
  })),
);

// Distinct from the empty-selection placeholder: this is what shows *inside*
// the open panel when there's nothing left to pick, whether that's because
// no servers are configured at all or because the typed filter matched none.
const noOptionsText = computed(() =>
  serverStore.profiles.length === 0 ? "No servers configured" : "No matching servers",
);
</script>

<template>
  <div class="server-switcher" :class="{ collapsed }" data-tour="server-select">
    <!-- Collapsed: a server icon with a status dot; clicking expands the sidebar to pick a server. -->
    <button
      v-if="collapsed"
      type="button"
      class="server-collapsed-btn"
      :class="
        serverStore.activeServer
          ? (serverStore.connectionStatus[serverStore.activeServer.id] ?? 'unknown')
          : 'unknown'
      "
      :data-tooltip="
        serverStore.activeServer
          ? `${serverStore.activeServer.name} (${serverStore.connectionStatus[serverStore.activeServer.id] ?? 'unknown'}) — click to switch server`
          : 'No server configured'
      "
      data-tooltip-placement="right"
      :aria-label="
        serverStore.activeServer
          ? `Server: ${serverStore.activeServer.name}. Expand sidebar to switch`
          : 'Expand sidebar to select a server'
      "
      @click="$emit('expand')"
    >
      <ServerIcon />
      <span class="dot"></span>
    </button>
    <SearchableSelect
      v-else
      class="server-select"
      label="Server"
      :options="serverOptions"
      :model-value="serverStore.activeServerId"
      :placeholder="serverStore.profiles.length === 0 ? 'No servers configured' : 'Select a server'"
      search-placeholder="Search servers..."
      :no-options-text="noOptionsText"
      @update:model-value="switchServer"
    >
      <!-- Badge on the rows only: the closed control stays narrow in the sidebar. -->
      <template #option="{ option }">
        <span class="server-option">
          <span class="server-option-label">{{ option.label }}</span>
          <ServerTypeBadge
            v-if="serverTypeOf(option.value)"
            :server-type="serverTypeOf(option.value)!"
          />
        </span>
      </template>
    </SearchableSelect>
    <div
      v-if="serverStore.activeServer && !collapsed"
      class="connection-indicator"
      :class="serverStore.connectionStatus[serverStore.activeServer.id] ?? 'unknown'"
    >
      <span class="dot"></span>
      <span class="status-text">
        {{ serverStore.connectionStatus[serverStore.activeServer.id] ?? "unknown" }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.server-switcher {
  padding: 12px 16px;
  border-bottom: 1px solid var(--color-border);
}

.server-select {
  width: 100%;
}

.server-switcher.collapsed {
  padding: 12px 8px;
  display: flex;
  justify-content: center;
}

.server-collapsed-btn {
  position: relative;
  width: 36px;
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  color: var(--color-text-secondary);
  cursor: pointer;
}
.server-collapsed-btn:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}
.server-collapsed-btn:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 1px;
}
.server-collapsed-btn :deep(svg) {
  width: 16px;
  height: 16px;
}
.server-collapsed-btn .dot {
  position: absolute;
  top: 3px;
  right: 3px;
  width: 8px;
  height: 8px;
  border: 1.5px solid var(--color-bg-secondary);
  box-sizing: content-box;
}
.server-collapsed-btn.connected .dot {
  background: var(--color-success);
}
.server-collapsed-btn.error .dot {
  background: var(--color-error);
}

.server-select :deep(.searchable-select-label) {
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.5px;
  color: var(--color-text-muted);
  margin-bottom: 6px;
  cursor: pointer;
}

.server-select :deep(.searchable-select-control) {
  font-size: 12px;
}

.server-option {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.server-option-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.server-option :deep(.badge) {
  flex-shrink: 0;
  font-size: 10px;
  padding: 1px 6px;
}

.connection-indicator {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 6px;
  font-size: 11px;
  color: var(--color-text-muted);
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--color-text-muted);
}

.connection-indicator.connected .dot {
  background: var(--color-success);
}
.connection-indicator.error .dot {
  background: var(--color-error);
}

.status-text {
  text-transform: capitalize;
}
</style>
