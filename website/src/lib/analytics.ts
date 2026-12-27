// Cookieless Matomo tracking for the website (OEH-200, ADR-0041).
//
// Hard rule: shared content never reaches Matomo. `open.html` carries queries
// and server URLs in its query string and `q.html` carries a query after `#`,
// so URLs are rebuilt from an allowlist and events only send fixed labels,
// never link text or link targets.
//
// Requests go straight to Matomo's Tracking HTTP API; no Matomo script is
// loaded. matomo.js would run with full access to pages that show the shared
// query, and what it collects can be changed in the Matomo UI, outside this
// repo and its tests.

const HOST = "openehr-explorer.dev";
// Set at build time (see pages.yml). Not secrets, since every visitor's browser
// sends them. A build without them doesn't track.
const MATOMO_HOST = import.meta.env.PUBLIC_MATOMO_HOST;
const SITE_ID = import.meta.env.PUBLIC_MATOMO_SITE_ID;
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
  if (!/open-?ehr[.-]explorer/i.test(text)) return null;
  if (/\bbrew install\b/.test(text)) return ["Install", "macos", "homebrew"];
  if (/\bscoop install\b/.test(text)) return ["Install", "windows", "scoop"];
  if (/\b(yay|paru) -S\b/.test(text)) return ["Install", "linux", "aur"];
  if (/\bapt(-get)? install\b/.test(text))
    return ["Install", "linux", /\.deb\b/.test(text) ? "deb" : "apt"];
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

export function browserAsksNotToTrack(): boolean {
  const nav = navigator as Navigator & { globalPrivacyControl?: boolean };
  return nav.globalPrivacyControl === true || nav.doNotTrack === "1";
}

export function startAnalytics(): void {
  if (!MATOMO_HOST || !SITE_ID) return;
  // Only the live site: no local, preview or fork traffic.
  if (location.hostname !== HOST || isOptedOut() || browserAsksNotToTrack())
    return;

  const page = {
    idsite: SITE_ID,
    rec: "1",
    apiv: "1",
    send_image: "0",
    url: safePageUrl(location.href),
    urlref: safeReferrer(document.referrer),
    // The static <title> from the HTML; link content never goes into it.
    action_name: document.title,
    // Ties this page's events to its page view. New on every page, not stored.
    pv_id: crypto.randomUUID().slice(0, 6),
  };
  const send = (extra: Record<string, string> = {}) => {
    // Checked every time: the visitor may have opted out on this page.
    if (isOptedOut()) return;
    void fetch(`https://${MATOMO_HOST}/matomo.php`, {
      method: "POST",
      body: new URLSearchParams({ ...page, ...extra }),
      mode: "no-cors",
      // Lets a click be recorded while the browser is leaving the page.
      keepalive: true,
      credentials: "omit",
      // The Referer header would otherwise follow the browser's default.
      referrerPolicy: "origin",
    }).catch(() => {});
  };
  send();

  const track = (event: TrackedEvent | null) => {
    if (!event) return;
    const [e_c, e_a, e_n] = event;
    // ca=1: not a page view.
    send({ ca: "1", e_c, e_a, ...(e_n ? { e_n } : {}) });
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
