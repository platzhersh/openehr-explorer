// Shared lookup of the latest GitHub release, used by the hero download
// button and the install section. Asset file names embed the version, so
// direct download links can't be hardcoded; they're resolved at runtime
// from the GitHub API (cached in sessionStorage). Callers should fall back
// to RELEASES_URL while this is pending or if it returns null.

export type OsId = "macos" | "windows" | "linux";

export interface ReleaseAsset {
  name: string;
  size: number;
  browser_download_url: string;
}

export interface LatestRelease {
  version: string | null;
  assets: ReleaseAsset[];
}

export const REPO = "platzhersh/openehr-explorer";
export const RELEASES_URL = `https://github.com/${REPO}/releases/latest`;

/**
 * The installer most visitors on each OS want, matched by file-name suffix
 * (the version is in the name, so the full name can't be hardcoded).
 *
 * These must keep matching the bundle names Tauri produces. If a name changes
 * (different arch suffix, renamed bundle, ...) the buttons don't error: they
 * silently fall back to the Releases page / Quick start section. The release
 * checklist in RELEASING.md ("Verify") covers checking the buttons after each
 * release; InstallTabs.vue also keeps its own patterns for the secondary
 * downloads (MSI, portable ZIP, AppImage), so update both together.
 */
export const PRIMARY_ASSET: Record<OsId, RegExp> = {
  macos: /_universal\.dmg$/,
  windows: /_x64-setup\.exe$/,
  linux: /_amd64\.deb$/,
};

const CACHE_KEY = "oe-latest-release";
const CACHE_MS = 30 * 60 * 1000;

interface RawRelease {
  tag_name?: string;
  assets?: ReleaseAsset[];
}

function toRelease(data: RawRelease): LatestRelease {
  return {
    version: data.tag_name?.replace(/^v/, "") ?? null,
    assets: (data.assets ?? []).map((a) => ({ name: a.name, size: a.size, browser_download_url: a.browser_download_url })),
  };
}

let inflight: Promise<LatestRelease | null> | null = null;

async function fetchRelease(): Promise<LatestRelease | null> {
  try {
    const cached = sessionStorage.getItem(CACHE_KEY);
    if (cached) {
      const { at, data } = JSON.parse(cached);
      if (Date.now() - at < CACHE_MS) return data as LatestRelease;
    }
  } catch {
    // sessionStorage unavailable or corrupt — fall through to a fetch.
  }
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: "application/vnd.github+json" } });
    if (!res.ok) return null;
    const release = toRelease(await res.json());
    try {
      sessionStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), data: release }));
    } catch {
      // Cache is best-effort.
    }
    return release;
  } catch {
    // Offline or rate-limited.
    return null;
  }
}

/** Resolves to null on any failure; never rejects. Concurrent callers share one request. */
export function loadLatestRelease(): Promise<LatestRelease | null> {
  inflight ??= fetchRelease();
  return inflight;
}

export function findAsset(release: LatestRelease | null, match: RegExp): ReleaseAsset | undefined {
  return release?.assets.find((a) => match.test(a.name));
}

/**
 * Windows installers are also served from this site (see RELEASING.md,
 * "Installer hosting"), because Edge/SmartScreen distrusts the redirect from
 * GitHub to its one-off signed CDN URLs ("isn't commonly downloaded"), while a
 * stable first-party URL does not trigger that. Only versions listed in
 * website/store-versions.txt are hosted, and the site deploys separately from
 * the release, so probe the same-origin URL and fall back to GitHub's.
 */
export async function preferHostedUrl(release: LatestRelease | null, asset: ReleaseAsset): Promise<string> {
  if (!release?.version || !/\.(exe|msi)$/.test(asset.name)) return asset.browser_download_url;
  const url = `/downloads/${release.version}/${asset.name}`;
  try {
    const res = await fetch(url, { method: "HEAD" });
    const type = res.headers.get("content-type") ?? "";
    // Pages may answer unknown paths with an HTML 404 page; require a real file.
    if (res.ok && !type.includes("text/html")) return url;
  } catch {
    // Offline or blocked: use GitHub.
  }
  return asset.browser_download_url;
}
