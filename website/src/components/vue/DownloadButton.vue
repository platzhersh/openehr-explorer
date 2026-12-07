<script setup lang="ts">
// Labels the primary CTA for the visitor's OS (e.g. "Download for macOS",
// detection in lib/detectOs.ts). Once the latest release has loaded, the
// button links straight to that OS's installer; until then (or on mobile /
// if the lookup fails) it jumps to the Quick start section.
import { computed, onMounted, ref } from "vue";
import { detectOS } from "../../lib/detectOs";
import { PRIMARY_ASSET, findAsset, loadLatestRelease, preferHostedUrl, type OsId } from "../../lib/latestRelease";

const OS_LABEL: Record<OsId, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };

const os = ref<OsId | null>(null);
// Fallback: scroll to the install section, which lists every option.
const href = ref("#quickstart");
const label = computed(() => (os.value ? `Download for ${OS_LABEL[os.value]}` : "Download"));

onMounted(() => {
  const detected = detectOS();
  if (!detected) return;
  os.value = detected;
  void loadLatestRelease().then((release) => {
    const asset = findAsset(release, PRIMARY_ASSET[detected]);
    if (!asset) return;
    href.value = asset.browser_download_url;
    void preferHostedUrl(release, asset).then((url) => (href.value = url));
  });
});
</script>

<template>
  <a :href="href" class="btn btn-primary">
    <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M12 3v12m0 0-5-5m5 5 5-5M4 20h16" />
    </svg>
    <span>{{ label }}</span>
  </a>
</template>

<style scoped>
/*
 * .btn-primary's chrome is defined here rather than relied on from
 * index.astro's page-level styles: Astro does stamp its scope
 * attribute onto this component's SSR'd root element (this component
 * has exactly one root, so Vue's attribute fallthrough carries it
 * along), which is why the real page renders correctly today — but
 * that's an incidental mechanism, not something to depend on, and it
 * doesn't apply at all in Storybook (see ADR-0026), which never loads
 * index.astro's CSS. Self-contained styling matches the other website
 * Vue components (see ADR-0025).
 */
.btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 12px 28px;
  border-radius: var(--radius);
  font-size: 1rem;
  font-weight: 500;
  font-family: var(--font-sans);
  cursor: pointer;
  transition:
    background-color 0.2s,
    color 0.2s;
  text-decoration: none;
}
.btn:hover {
  text-decoration: none;
}
.btn-primary {
  background: var(--primary-dim);
  color: #fff;
  border: none;
}
.btn-primary:hover {
  background: var(--primary);
  color: var(--bg);
}
</style>
