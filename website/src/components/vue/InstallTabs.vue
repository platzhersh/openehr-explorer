<script setup lang="ts">
// Install section for the landing page. Aimed at everyone, not just
// developers: the visitor's OS is detected and its tab pre-selected, each
// tab leads with a big download button plus plain-language steps, and the
// terminal one-liners (Homebrew / Scoop / apt) are tucked into a
// "Prefer the terminal?" disclosure. Direct download links are resolved
// from the latest GitHub release at runtime (asset names embed the
// version, so they can't be hardcoded); until that resolves, or if it
// fails, buttons fall back to the Releases page.
import { computed, onMounted, ref } from "vue";
import CodeBlock from "./CodeBlock.vue";

type OsId = "macos" | "windows" | "linux";
type Segment = { comment: string } | { cmd: string };

interface Download {
  label: string;
  hint: string;
  match: RegExp;
}

interface Os {
  id: OsId;
  name: string;
  tagline: string;
  primary: Download;
  others: Download[];
  steps: string[];
  trust: { badge: string; detail: string };
  terminalTitle: string;
  terminal: Segment[];
  note?: string;
}

interface ReleaseAsset {
  name: string;
  size: number;
  browser_download_url: string;
}

const REPO = "platzhersh/openehr-explorer";
const RELEASES_URL = `https://github.com/${REPO}/releases/latest`;
const CACHE_KEY = "oe-latest-release";
const CACHE_MS = 30 * 60 * 1000;

const systems: Os[] = [
  {
    id: "macos",
    name: "macOS",
    tagline: "Apple silicon & Intel, one universal app",
    primary: { label: "Download for macOS", hint: ".dmg", match: /_universal\.dmg$/ },
    others: [],
    steps: ["Open the downloaded .dmg file", "Drag openEHR Explorer into Applications", "Launch it from Launchpad — no warnings"],
    trust: { badge: "Signed & notarized by Apple", detail: "Developer ID–signed and notarized, so macOS opens it without a Gatekeeper warning." },
    terminalTitle: "Homebrew",
    terminal: [{ cmd: "brew install --cask platzhersh/openehr-explorer/openehr-explorer" }],
  },
  {
    id: "windows",
    name: "Windows",
    tagline: "64-bit Windows",
    primary: { label: "Download for Windows", hint: "installer .exe", match: /_x64-setup\.exe$/ },
    others: [
      { label: "MSI package", hint: "for IT deployment", match: /_x64_en-US\.msi$/ },
      { label: "Portable ZIP", hint: "no install needed", match: /_x64-portable\.zip$/ },
    ],
    steps: ["Run the downloaded installer", "Follow the prompts", "Open openEHR Explorer from the Start menu"],
    trust: { badge: "Authenticode-signed", detail: "Signed with an Open Source Developer certificate. SmartScreen may still warn while download reputation builds: click “More info” → “Run anyway”." },
    terminalTitle: "Scoop",
    terminal: [
      { cmd: "scoop bucket add openehr-explorer https://github.com/platzhersh/scoop-openehr-explorer" },
      { cmd: "scoop install openehr-explorer" },
    ],
    note: "winget support is planned.",
  },
  {
    id: "linux",
    name: "Linux",
    tagline: "Debian, Ubuntu and most other distros (amd64)",
    primary: { label: "Download .deb", hint: "Debian / Ubuntu", match: /_amd64\.deb$/ },
    others: [{ label: "AppImage", hint: "any distro, no install", match: /_amd64\.AppImage$/ }],
    steps: ["Double-click the .deb to install it (or make the AppImage executable and run it)", "Open openEHR Explorer from your app menu"],
    trust: { badge: "GPG-signed apt repository", detail: "Add the apt repository once and updates arrive with your normal system updates." },
    terminalTitle: "apt (recommended — gets automatic updates)",
    terminal: [
      {
        cmd: "curl -fsSL https://raw.githubusercontent.com/platzhersh/apt-openehr-explorer/main/openehr-explorer.gpg | sudo gpg --dearmor -o /usr/share/keyrings/openehr-explorer.gpg",
      },
      {
        cmd: 'echo "deb [signed-by=/usr/share/keyrings/openehr-explorer.gpg] https://raw.githubusercontent.com/platzhersh/apt-openehr-explorer/main stable main" | sudo tee /etc/apt/sources.list.d/openehr-explorer.list',
      },
      { cmd: "sudo apt update && sudo apt install open-ehr-explorer" },
    ],
  },
];

const active = ref<OsId>("macos");
const detected = ref<OsId | null>(null);
const version = ref<string | null>(null);
const assets = ref<ReleaseAsset[]>([]);

const os = computed(() => systems.find((s) => s.id === active.value) ?? systems[0]);

function detectOS(): OsId | null {
  const ua = (navigator.userAgent || "").toLowerCase();
  if (/iphone|ipad|ipod|android/.test(ua)) return null;
  const uaData = (navigator as Navigator & { userAgentData?: { mobile?: boolean; platform?: string } }).userAgentData;
  if (uaData?.mobile) return null;
  const p = ((uaData?.platform || "") + " " + ua).toLowerCase();
  if (p.includes("win")) return "windows";
  if (p.includes("mac")) return navigator.maxTouchPoints > 1 ? null : "macos";
  if (p.includes("linux")) return "linux";
  return null;
}

function findAsset(d: Download): ReleaseAsset | undefined {
  return assets.value.find((a) => d.match.test(a.name));
}

function href(d: Download): string {
  return findAsset(d)?.browser_download_url ?? RELEASES_URL;
}

function size(d: Download): string {
  const a = findAsset(d);
  return a ? `${(a.size / 1024 / 1024).toFixed(1)} MB` : "";
}

function applyRelease(data: { tag_name?: string; assets?: ReleaseAsset[] }) {
  version.value = data.tag_name?.replace(/^v/, "") ?? null;
  assets.value = data.assets ?? [];
}

async function loadRelease() {
  try {
    const cached = sessionStorage.getItem(CACHE_KEY);
    if (cached) {
      const { at, data } = JSON.parse(cached);
      if (Date.now() - at < CACHE_MS) return applyRelease(data);
    }
  } catch {
    // sessionStorage unavailable or corrupt — fall through to a fetch.
  }
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: "application/vnd.github+json" } });
    if (!res.ok) return;
    const data = await res.json();
    applyRelease(data);
    try {
      sessionStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), data: { tag_name: data.tag_name, assets: data.assets.map((a: ReleaseAsset) => ({ name: a.name, size: a.size, browser_download_url: a.browser_download_url })) } }));
    } catch {
      // Cache is best-effort.
    }
  } catch {
    // Offline or rate-limited — buttons keep pointing at the Releases page.
  }
}

function onTabKey(e: KeyboardEvent, i: number) {
  if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
  const next = (i + (e.key === "ArrowRight" ? 1 : systems.length - 1)) % systems.length;
  active.value = systems[next].id;
  (document.getElementById(`install-tab-${systems[next].id}`) as HTMLElement | null)?.focus();
  e.preventDefault();
}

onMounted(() => {
  const d = detectOS();
  if (d) {
    detected.value = d;
    active.value = d;
  }
  void loadRelease();
});
</script>

<template>
  <div class="install">
    <div class="tabs" role="tablist" aria-label="Operating system">
      <button
        v-for="(s, i) in systems"
        :id="`install-tab-${s.id}`"
        :key="s.id"
        type="button"
        role="tab"
        class="tab"
        :class="{ active: active === s.id }"
        :aria-selected="active === s.id"
        :aria-controls="`install-panel-${s.id}`"
        :tabindex="active === s.id ? 0 : -1"
        @click="active = s.id"
        @keydown="onTabKey($event, i)"
      >
        <svg v-if="s.id === 'macos'" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="12" rx="2" />
          <path d="M8 20h8M12 16v4" />
        </svg>
        <svg v-else-if="s.id === 'windows'" viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true">
          <rect x="3" y="3" width="8.2" height="8.2" rx="1" />
          <rect x="12.8" y="3" width="8.2" height="8.2" rx="1" />
          <rect x="3" y="12.8" width="8.2" height="8.2" rx="1" />
          <rect x="12.8" y="12.8" width="8.2" height="8.2" rx="1" />
        </svg>
        <svg v-else viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="m7 10 3 2-3 2M12 15h5" />
        </svg>
        {{ s.name }}
        <span v-if="detected === s.id" class="tab-hint">Your system</span>
      </button>
    </div>

    <div :id="`install-panel-${os.id}`" class="panel" role="tabpanel" :aria-labelledby="`install-tab-${os.id}`">
      <div class="panel-main">
        <div class="panel-head">
          <p class="tagline">{{ os.tagline }}</p>
          <a :href="href(os.primary)" class="btn-download" :download="findAsset(os.primary) ? '' : undefined">
            <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M12 3v12m0 0-5-5m5 5 5-5M4 20h16" />
            </svg>
            <span>{{ os.primary.label }}</span>
          </a>
          <p class="meta">
            <template v-if="version">v{{ version }}</template>
            <template v-if="size(os.primary)"> &middot; {{ size(os.primary) }}</template>
            <template v-if="version"> &middot; </template>
            <span>{{ os.primary.hint }}</span>
          </p>
          <p v-if="os.others.length" class="others">
            Also available:
            <template v-for="(o, i) in os.others" :key="o.label">
              <template v-if="i > 0">, </template>
              <a :href="href(o)">{{ o.label }}</a>{{ " " }}<span class="other-hint">({{ o.hint }})</span>
            </template>
          </p>
        </div>

        <ol class="steps">
          <li v-for="(step, i) in os.steps" :key="i">
            <span class="step-num">{{ i + 1 }}</span>
            <span>{{ step }}</span>
          </li>
        </ol>
      </div>

      <div class="trust">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M12 3 4 6v6c0 4.5 3.2 8 8 9 4.8-1 8-4.5 8-9V6l-8-3Z" />
          <path d="m9 12 2 2 4-4" />
        </svg>
        <div>
          <strong>{{ os.trust.badge }}</strong>
          <p>{{ os.trust.detail }}</p>
        </div>
      </div>

      <details class="terminal">
        <summary>Prefer the terminal? Install with {{ os.terminalTitle }}</summary>
        <CodeBlock :segments="os.terminal" />
        <p v-if="os.note" class="terminal-note">{{ os.note }}</p>
      </details>
    </div>

    <p class="footer-note">
      Free and open source. Need another build, older versions or checksums?
      <a href="https://github.com/platzhersh/openehr-explorer/releases">All releases on GitHub</a>.
    </p>
  </div>
</template>

<style scoped>
.install {
  max-width: 800px;
  margin: 0 auto;
}

.tabs {
  display: flex;
  gap: 8px;
  justify-content: center;
  flex-wrap: wrap;
  margin-bottom: 20px;
}

.tab {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 10px 20px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 999px;
  color: var(--text-secondary);
  font-family: var(--font-sans);
  font-size: 0.95rem;
  font-weight: 500;
  cursor: pointer;
  transition:
    background 0.15s,
    color 0.15s,
    border-color 0.15s;
}

.tab:hover {
  background: var(--surface-hover);
  color: var(--text);
}

.tab:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: 2px;
}

.tab.active {
  background: var(--primary-bg);
  border-color: var(--primary);
  color: var(--primary);
}

.tab-hint {
  font-size: 0.7rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--primary-dim);
  color: #fff;
}

.panel {
  background: linear-gradient(180deg, var(--surface) 0%, var(--bg-secondary) 100%);
  border: 1px solid var(--border);
  border-radius: 16px;
  padding: 36px 32px 28px;
  box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
}

.panel-main {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 32px;
  align-items: center;
}

.panel-head {
  text-align: center;
}

.tagline {
  color: var(--text-secondary);
  font-size: 0.95rem;
  margin-bottom: 16px;
}

.btn-download {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 16px 32px;
  border-radius: 10px;
  background: var(--hero-gradient);
  color: #0d1117;
  font-size: 1.1rem;
  font-weight: 600;
  text-decoration: none;
  box-shadow: 0 6px 20px rgba(100, 255, 218, 0.2);
  transition:
    transform 0.15s,
    box-shadow 0.15s;
}

.btn-download:hover {
  transform: translateY(-2px);
  box-shadow: 0 10px 28px rgba(100, 255, 218, 0.3);
  text-decoration: none;
}

.btn-download:focus-visible {
  outline: 2px solid #fff;
  outline-offset: 3px;
}

.meta {
  margin-top: 10px;
  font-size: 0.85rem;
  color: var(--text-muted);
}

.others {
  margin-top: 14px;
  font-size: 0.9rem;
  color: var(--text-secondary);
}

.other-hint {
  color: var(--text-muted);
  font-size: 0.85rem;
}

.steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.steps li {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  color: var(--text);
  font-size: 0.95rem;
  line-height: 1.5;
}

.step-num {
  flex: none;
  width: 26px;
  height: 26px;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--primary-bg);
  border: 1px solid var(--primary-border);
  color: var(--primary);
  font-size: 0.8rem;
  font-weight: 600;
}

.trust {
  display: flex;
  gap: 14px;
  align-items: flex-start;
  margin-top: 28px;
  padding: 14px 18px;
  background: var(--primary-bg);
  border: 1px solid var(--primary-border);
  border-radius: 10px;
  color: var(--primary);
}

.trust strong {
  color: var(--text);
  font-size: 0.95rem;
}

.trust p {
  margin: 2px 0 0;
  color: var(--text-secondary);
  font-size: 0.85rem;
  line-height: 1.5;
}

.trust svg {
  flex: none;
  margin-top: 2px;
}

.terminal {
  margin-top: 20px;
}

.terminal summary {
  cursor: pointer;
  color: var(--text-secondary);
  font-size: 0.9rem;
  padding: 4px 0;
  width: fit-content;
}

.terminal summary:hover {
  color: var(--primary);
}

.terminal summary:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: 2px;
}

.terminal-note,
.footer-note {
  font-size: 0.85rem;
  color: var(--text-muted);
}

.footer-note {
  text-align: center;
  margin-top: 20px;
}

@media (max-width: 640px) {
  .panel {
    padding: 28px 18px 22px;
  }
  .panel-main {
    grid-template-columns: 1fr;
    gap: 24px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .btn-download,
  .tab {
    transition: none;
  }
  .btn-download:hover {
    transform: none;
  }
}
</style>
