// Cookieless Matomo tracking for the website (OEH-200, ADR-0041).
//
// Hard rule: shared content never reaches Matomo. `open.html` carries queries
// and server URLs in its query string and `q.html` carries a query after `#`,
// so URLs are rebuilt from an allowlist and events only send fixed labels,
// never link text or link targets. That is also why this does not use Matomo
// Tag Manager or enableLinkTracking(): both report raw URLs.

const HOST = "openehr-explorer.dev";
const MATOMO_HOST = "bjjvideoanalyzerjwmyrondigitaloceanapp.matomo.cloud";
const SITE_ID = "2";
const OPT_OUT_KEY = "analytics-opt-out";
const REPO = "/platzhersh/openehr-explorer";

const ALLOWED_PARAMS = [
  "src",
  "utm_source",
  "utm_medium",
  "utm_campaign",
  "utm_content",
  "mtm_source",
  "mtm_medium",
  "mtm_campaign",
  "mtm_content",
];
// Short plain labels only, so a query can't travel in an allowed parameter.
const LABEL = /^[A-Za-z0-9._-]{1,64}$/;
const LINK_ACTIONS = [
  "open-query",
  "add-server",
  "add-sandbox",
  "open-collection",
];

export type TrackedEvent = [category: string, action: string, name?: string];

function parse(url: string): URL | null {
  try {
    return new URL(url);
  } catch {
    return null;
  }
}

/** The page URL without its hash and without any parameter that isn't a known label. */
export function safePageUrl(href: string): string {
  const url = new URL(href);
  const kept = new URLSearchParams();
  for (const key of ALLOWED_PARAMS) {
    const value = url.searchParams.get(key);
    if (value && LABEL.test(value)) kept.set(key, value);
  }
  const query = kept.toString();
  return url.origin + url.pathname + (query ? `?${query}` : "");
}

/** The referrer without query string and hash. */
export function safeReferrer(referrer: string): string {
  const url = parse(referrer);
  return url && /^https?:$/.test(url.protocol) ? url.origin + url.pathname : "";
}

/** Platform and package type of an installer file name; must cover the asset filter in ADR-0038. */
function installer(path: string): TrackedEvent | null {
  const file = path.slice(path.lastIndexOf("/") + 1).toLowerCase();
  if (file.endsWith(".dmg")) return ["Install", "macos", "dmg"];
  if (file.endsWith(".msi")) return ["Install", "windows", "msi"];
  if (file.endsWith(".exe")) return ["Install", "windows", "exe"];
  if (file.endsWith(".zip")) return ["Install", "windows", "portable"];
  if (file.endsWith(".deb")) return ["Install", "linux", "deb"];
  if (file.endsWith(".appimage")) return ["Install", "linux", "appimage"];
  return null;
}

/** The event for a clicked link, or null if the link isn't tracked. */
export function eventForLink(href: string): TrackedEvent | null {
  const url = parse(href);
  if (!url) return null;
  if (url.protocol === "openehr-explorer:") {
    const action = LINK_ACTIONS.find((a) =>
      href.startsWith(`openehr-explorer://${a}`),
    );
    if (!action) return null;
    const src = url.searchParams.get("src") ?? "";
    return LABEL.test(src)
      ? ["Open in app", action, src]
      : ["Open in app", action];
  }
  if (url.hostname === "apps.microsoft.com")
    return ["Install", "windows", "microsoft-store"];
  if (url.hostname === HOST && url.pathname.startsWith("/downloads/")) {
    return installer(url.pathname);
  }
  if (
    url.hostname === "github.com" &&
    `${url.pathname}/`.startsWith(`${REPO}/`)
  ) {
    if (url.pathname.startsWith(`${REPO}/releases/download/`))
      return installer(url.pathname);
    return [
      "GitHub",
      url.pathname.startsWith(`${REPO}/releases`) ? "releases" : "repository",
    ];
  }
  return null;
}

/** The event for a copied install command, or null for any other code block. */
export function eventForCommand(text: string): TrackedEvent | null {
  if (/\bbrew install\b/.test(text)) return ["Install", "macos", "homebrew"];
  if (/\bscoop install\b/.test(text)) return ["Install", "windows", "scoop"];
  if (/\bapt(-get)? install\b.*open-?ehr[.-]explorer/i.test(text))
    return ["Install", "linux", "apt"];
  return null;
}

export function isOptedOut(): boolean {
  try {
    return localStorage.getItem(OPT_OUT_KEY) === "1";
  } catch {
    return false;
  }
}

/** Returns false if the browser doesn't let us store the choice. */
export function setOptedOut(optOut: boolean): boolean {
  try {
    if (optOut) localStorage.setItem(OPT_OUT_KEY, "1");
    else localStorage.removeItem(OPT_OUT_KEY);
    return true;
  } catch {
    return false;
  }
}

function browserAsksNotToTrack(): boolean {
  const nav = navigator as Navigator & { globalPrivacyControl?: boolean };
  return nav.globalPrivacyControl === true || nav.doNotTrack === "1";
}

export function startAnalytics(): void {
  // Only the live site: no local, preview or fork traffic.
  if (location.hostname !== HOST || isOptedOut() || browserAsksNotToTrack())
    return;

  const w = window as Window & { _paq?: unknown[][] };
  const paq = (w._paq ??= []);
  paq.push(
    ["disableCookies"],
    ["setCustomUrl", safePageUrl(location.href)],
    ["setReferrerUrl", safeReferrer(document.referrer)],
    ["setTrackerUrl", `https://${MATOMO_HOST}/matomo.php`],
    ["setSiteId", SITE_ID],
    ["trackPageView"],
  );

  const script = document.createElement("script");
  script.async = true;
  script.src = `https://cdn.matomo.cloud/${MATOMO_HOST}/matomo.js`;
  document.head.appendChild(script);

  const track = (event: TrackedEvent | null) => {
    // Checked again because the visitor may have opted out on this page.
    if (event && !isOptedOut()) w._paq?.push(["trackEvent", ...event]);
  };
  const onClick = (e: MouseEvent) => {
    if (!(e.target instanceof Element) || e.button > 1) return;
    const link = e.target.closest<HTMLAnchorElement>("a[href]");
    if (link) return track(eventForLink(link.href));
    if (e.target.closest("ms-store-badge"))
      return track(["Install", "windows", "microsoft-store"]);
    if (e.target.closest(".code-copy-btn")) {
      // Joined with newlines: textContent would run the command lines together.
      const lines =
        e.target.closest(".code-block")?.querySelectorAll(".code-line") ?? [];
      track(
        eventForCommand([...lines].map((line) => line.textContent).join("\n")),
      );
    }
  };
  document.addEventListener("click", onClick, true);
  document.addEventListener("auxclick", onClick, true);
}
