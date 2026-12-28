<script setup lang="ts">
// "Open in openEHR Explorer" badge, in the style of Railway's "Deploy on
// Railway" button. This component is the single source of truth: the PNG that
// READMEs embed (website/public/badge/open-in-explorer.png) is rendered from it
// by `node scripts/badge/render.mjs`. Re-run that script after changing it.
withDefaults(defineProps<{ label?: string }>(), { label: "Open in openEHR Explorer" });
</script>

<template>
  <span class="oie-badge">
    <span class="oie-badge__mark" aria-hidden="true">
      <svg
        viewBox="0 0 64 64"
        width="36"
        height="36"
        fill="none"
        stroke="#64ffda"
        stroke-linecap="round"
      >
        <polygon points="32,4 58,18 58,46 32,60 6,46 6,18" stroke-width="3" />
        <circle cx="28" cy="28" r="10" stroke-width="2.6" />
        <line x1="35" y1="35" x2="44" y2="44" stroke-width="3" />
      </svg>
    </span>
    <span class="oie-badge__label">{{ label }}</span>
  </span>
</template>

<style>
.oie-badge {
  display: inline-flex;
  align-items: center;
  gap: 16px;
  padding: 12px 28px 12px 12px;
  border-radius: 14px;
  background:
    linear-gradient(180deg, rgba(255, 255, 255, 0.14) 0%, rgba(255, 255, 255, 0) 55%),
    linear-gradient(110deg, #0f3460 0%, #14607c 55%, #1b9a8c 100%);
  box-shadow:
    inset 0 0 0 1px rgba(255, 255, 255, 0.18),
    0 2px 6px rgba(15, 52, 96, 0.35);
  color: #fff;
  font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  white-space: nowrap;
}
.oie-badge__mark {
  display: grid;
  place-items: center;
  width: 56px;
  height: 56px;
  border-radius: 10px;
  background: #0a1c36;
  box-shadow: inset 0 0 0 1px rgba(100, 255, 218, 0.25);
}
.oie-badge__label {
  font-size: 26px;
  font-weight: 700;
  letter-spacing: -0.4px;
  line-height: 1;
}
</style>
