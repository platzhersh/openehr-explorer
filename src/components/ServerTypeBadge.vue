<script setup lang="ts">
/**
 * ServerTypeBadge — pill showing a server profile's CDR type, tinted in the
 * vendor's (approximate) brand color: EHRbase red, Better blue, FerroEHR
 * brown, generic orange. Shared by the Server Profiles list and the Server
 * Type select so both stay visually consistent. Text colors are light enough
 * for WCAG AA on the dark surfaces.
 */
import { SERVER_TYPE_LABELS } from "../lib/serverLabels";

defineProps<{ serverType: string }>();
</script>

<template>
  <span class="badge server-type-badge" :data-server-type="serverType">{{
    SERVER_TYPE_LABELS[serverType] ?? serverType
  }}</span>
</template>

<style scoped>
.server-type-badge {
  --vendor: var(--color-text-secondary);
  --vendor-text: var(--color-text-secondary);
  color: var(--vendor-text);
  border-color: color-mix(in srgb, var(--vendor) 60%, transparent);
  background: color-mix(in srgb, var(--vendor) 16%, var(--color-surface));
}
.server-type-badge[data-server-type="ehrbase"] {
  --vendor: #e5384a;
  --vendor-text: #ff9aa5;
}
.server-type-badge[data-server-type="better_platform"] {
  --vendor: #1a73e8;
  --vendor-text: #8dbcff;
}
.server-type-badge[data-server-type="ferro_ehr"] {
  --vendor: #b5763c;
  --vendor-text: #e3b98e;
}
.server-type-badge[data-server-type="generic"] {
  --vendor: #ff8a1f;
  --vendor-text: #ffbf80;
}
</style>
