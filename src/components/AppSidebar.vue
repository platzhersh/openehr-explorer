<script setup lang="ts">
import { useRoute } from "vue-router";
import type { Component } from "vue";
import DashboardIcon from "./DashboardIcon.vue";
import DatabaseIcon from "./DatabaseIcon.vue";
import TemplateIcon from "./TemplateIcon.vue";
import QueryIcon from "./QueryIcon.vue";
import BookIcon from "./BookIcon.vue";
import GuideIcon from "./GuideIcon.vue";
import ServerIcon from "./ServerIcon.vue";
import { ref, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useAnalytics } from "../composables/useAnalytics";
import { useWhatsNewStore } from "../stores/whatsNew";
import { useModifierHeld } from "../composables/useModifierHeld";
import {
  isMacPlatform,
  navItems,
  SETTINGS_SHORTCUT_KEY,
  shortcutKeyForIndex,
} from "../lib/navShortcuts";

defineProps<{ collapsed?: boolean }>();

const route = useRoute();
const analytics = useAnalytics();
const whatsNewStore = useWhatsNewStore();
const appVersion = ref<string>("");

// Same glyphs as the Dashboard stat cards where one exists.
const navIcons: Record<string, Component> = {
  "/dashboard": DashboardIcon,
  "/ehrs": DatabaseIcon,
  "/templates": TemplateIcon,
  "/aql": QueryIcon,
  "/terminology": BookIcon,
  "/servers": ServerIcon,
};

const isMac = isMacPlatform();
const modLabel = isMac ? "⌘" : "Ctrl+";
const { held: modifierHeld } = useModifierHeld(isMac);

function isActive(path: string): boolean {
  return route.path.startsWith(path);
}

async function openDocumentation() {
  await openUrl("https://openehr-explorer.dev/docs.html");
  void analytics.track("documentation_opened");
}

async function openGuides() {
  await openUrl("https://openehr-explorer.dev/guides.html");
  void analytics.track("guides_opened");
}

function openWhatsNew() {
  whatsNewStore.showLatest();
  void analytics.track("whats_new_shown", {
    version: whatsNewStore.entries[0]?.version ?? "unknown",
    source: "sidebar",
  });
}

onMounted(async () => {
  try {
    appVersion.value = await invoke<string>("get_app_version");
  } catch (error) {
    console.error("Failed to get app version:", error);
  }
});
</script>

<template>
  <nav class="sidebar-nav" :class="{ collapsed }">
    <div class="nav-main" data-tour="nav-tabs">
      <router-link
        v-for="(item, index) in navItems"
        :key="item.path"
        :to="item.path"
        class="nav-item"
        :class="{ active: isActive(item.path) }"
        :aria-current="isActive(item.path) ? 'page' : undefined"
        :data-tooltip="item.label"
        :data-tooltip-desc="item.description"
        :data-tooltip-keys="`Mod+${shortcutKeyForIndex(index)}`"
        data-tooltip-placement="right"
        :aria-label="item.label"
      >
        <span class="nav-icon"><component :is="navIcons[item.path]" /></span>
        <span v-if="!collapsed" class="nav-label">{{ item.label }}</span>
        <kbd v-if="modifierHeld && !collapsed" class="shortcut-hint" aria-hidden="true">
          {{ modLabel }}{{ shortcutKeyForIndex(index) }}
        </kbd>
      </router-link>
    </div>
    <div class="nav-bottom">
      <button
        v-if="appVersion"
        type="button"
        @click="openWhatsNew"
        class="version-display"
        :data-tooltip="`What's New (v${appVersion})`"
        data-tooltip-desc="See what changed in this version"
        data-tooltip-placement="right"
      >
        {{ collapsed ? appVersion : `v${appVersion}` }}
      </button>
      <div class="nav-divider"></div>
      <a
        @click="openDocumentation"
        @keydown.enter="openDocumentation"
        @keydown.space.prevent="openDocumentation"
        class="nav-item external-link"
        role="button"
        tabindex="0"
        data-tour="nav-docs"
        data-tooltip="Documentation"
        data-tooltip-desc="Open the docs in your browser"
        data-tooltip-keys="Mod+Shift+D"
        data-tooltip-placement="right"
        aria-label="Documentation"
      >
        <span class="nav-icon doc-icon">
          <svg
            width="14"
            height="14"
            viewBox="0 0 20 20"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
          >
            <path
              d="M6 2h8a2 2 0 012 2v12a2 2 0 01-2 2H6a2 2 0 01-2-2V4a2 2 0 012-2z"
              stroke="currentColor"
              stroke-width="1.5"
            />
            <path
              d="M7 7h6M7 11h6M7 15h4"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
            />
          </svg>
        </span>
        <span v-if="!collapsed" class="nav-label">Documentation</span>
        <svg
          v-if="!collapsed"
          class="external-icon"
          aria-hidden="true"
          width="10"
          height="10"
          viewBox="0 0 12 12"
          fill="none"
        >
          <path
            d="M3 1h8v8M11 1L1 11"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
          />
        </svg>
      </a>
      <a
        @click="openGuides"
        @keydown.enter="openGuides"
        @keydown.space.prevent="openGuides"
        class="nav-item external-link"
        role="button"
        tabindex="0"
        data-tooltip="Guides"
        data-tooltip-desc="Open tutorials and articles in your browser"
        data-tooltip-keys="Mod+Shift+G"
        data-tooltip-placement="right"
        aria-label="Guides"
      >
        <span class="nav-icon doc-icon"><GuideIcon /></span>
        <span v-if="!collapsed" class="nav-label">Guides</span>
        <svg
          v-if="!collapsed"
          class="external-icon"
          aria-hidden="true"
          width="10"
          height="10"
          viewBox="0 0 12 12"
          fill="none"
        >
          <path
            d="M3 1h8v8M11 1L1 11"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
          />
        </svg>
      </a>
      <router-link
        to="/settings"
        class="nav-item"
        :class="{ active: isActive('/settings') }"
        data-tour="nav-settings"
        data-tooltip="Settings"
        data-tooltip-desc="Preferences, updates and tours"
        data-tooltip-keys="Mod+,"
        data-tooltip-placement="right"
        aria-label="Settings"
      >
        <span class="nav-icon gear-icon">
          <svg
            width="14"
            height="14"
            viewBox="0 0 20 20"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
          >
            <path
              d="M10 12.5a2.5 2.5 0 100-5 2.5 2.5 0 000 5z"
              stroke="currentColor"
              stroke-width="1.5"
            />
            <path
              d="M16.2 12.2a1.3 1.3 0 00.26 1.43l.05.05a1.58 1.58 0 11-2.23 2.23l-.05-.05a1.3 1.3 0 00-1.43-.26 1.3 1.3 0 00-.79 1.19v.14a1.58 1.58 0 01-3.16 0v-.07a1.3 1.3 0 00-.85-1.19 1.3 1.3 0 00-1.43.26l-.05.05a1.58 1.58 0 11-2.23-2.23l.05-.05a1.3 1.3 0 00.26-1.43 1.3 1.3 0 00-1.19-.79h-.14a1.58 1.58 0 010-3.16h.07a1.3 1.3 0 001.19-.85 1.3 1.3 0 00-.26-1.43l-.05-.05a1.58 1.58 0 112.23-2.23l.05.05a1.3 1.3 0 001.43.26h.06a1.3 1.3 0 00.79-1.19v-.14a1.58 1.58 0 013.16 0v.07a1.3 1.3 0 00.79 1.19 1.3 1.3 0 001.43-.26l.05-.05a1.58 1.58 0 112.23 2.23l-.05.05a1.3 1.3 0 00-.26 1.43v.06a1.3 1.3 0 001.19.79h.14a1.58 1.58 0 010 3.16h-.07a1.3 1.3 0 00-1.19.79z"
              stroke="currentColor"
              stroke-width="1.5"
            />
          </svg>
        </span>
        <span v-if="!collapsed" class="nav-label">Settings</span>
        <kbd v-if="modifierHeld && !collapsed" class="shortcut-hint" aria-hidden="true">
          {{ modLabel }}{{ SETTINGS_SHORTCUT_KEY }}
        </kbd>
      </router-link>
    </div>
  </nav>
</template>

<style scoped>
.sidebar-nav {
  display: flex;
  flex-direction: column;
  padding: 8px;
  gap: 2px;
  flex: 1;
}

.nav-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.nav-bottom {
  margin-top: auto;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border-radius: var(--radius);
  color: var(--color-text-secondary);
  text-decoration: none;
  font-size: 13px;
  transition:
    background-color 0.15s,
    color 0.15s;
}
.nav-item:hover {
  background: var(--color-surface);
  color: var(--color-text);
}
.nav-item.active {
  background: var(--color-surface);
  color: var(--color-primary);
}

.nav-icon {
  width: 24px;
  height: 24px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  background: var(--color-bg-tertiary);
  font-size: 12px;
  font-weight: 700;
  font-family: var(--font-mono);
}
.nav-icon :deep(svg) {
  width: 14px;
  height: 14px;
}
.nav-item.active .nav-icon {
  background: var(--color-primary-dim);
  color: #fff;
}

.gear-icon,
.doc-icon {
  display: flex;
  align-items: center;
  justify-content: center;
}

.external-link {
  cursor: pointer;
  position: relative;
}

.external-icon {
  margin-left: auto;
  opacity: 0.5;
  transition: opacity 0.15s;
}

.external-link:hover .external-icon {
  opacity: 1;
}

.version-display {
  display: block;
  flex: 1;
  min-width: 0;
  padding: 8px 12px;
  text-align: left;
  font-size: 11px;
  font-family: var(--font-mono);
  color: var(--color-text-muted);
  letter-spacing: 0.3px;
  background: none;
  border: none;
  cursor: pointer;
  border-radius: var(--radius);
  transition:
    color 0.15s,
    background-color 0.15s;
}
.version-display:hover,
.version-display:focus-visible {
  color: var(--color-primary);
  background: var(--color-surface);
}

.shortcut-hint {
  margin-left: auto;
  padding: 1px 6px;
  border-radius: 4px;
  border: 1px solid var(--color-border);
  background: var(--color-bg-tertiary);
  color: var(--color-text);
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  line-height: 1.5;
}

.sidebar-nav.collapsed .nav-item {
  justify-content: center;
  padding: 8px 0;
}
.sidebar-nav.collapsed .version-display {
  padding: 6px 0;
  text-align: center;
  font-size: 10px;
}

.nav-divider {
  height: 1px;
  background: var(--color-border);
  margin: 8px 0;
}
</style>
