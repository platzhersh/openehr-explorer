<script setup lang="ts">
import { openUrl } from "@tauri-apps/plugin-opener";
import { INSTALL_URL } from "../lib/demo";
</script>

<template>
  <div class="demo-banner" role="note">
    <span>
      <strong>Demo with sample data</strong> – install openEHR Explorer to connect to your own CDR.
    </span>
    <button type="button" class="btn btn-primary" @click="openUrl(INSTALL_URL)">Install</button>
  </div>
</template>

<style scoped>
.demo-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.5rem 1rem;
  background: var(--color-bg-secondary, #16213e);
  border-bottom: 1px solid var(--color-border, #2a2a4a);
  color: var(--color-text, inherit);
  font-size: 0.875rem;
}
</style>
