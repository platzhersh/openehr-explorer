// Browser test for the website's analytics (OEH-200, ADR-0041). The hard rule:
// nothing from a shared link reaches Matomo.
//
// Usage: npm run test:website   (needs `npm ci` here and in website/)
//
// Builds the site with a made-up Matomo host and site id first.
// The built site is served from website/dist under its real hostname, because
// tracking only runs there. No request leaves the machine: DNS is disabled in
// the browser, and every request (Matomo's included) is answered here.
import { after, before, describe, it } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { deflateRawSync } from "node:zlib";
import { chromium } from "playwright";

const WEBSITE = join(import.meta.dirname, "../website");
const DIST = join(WEBSITE, "dist");
const MATOMO = { PUBLIC_MATOMO_HOST: "matomo.test", PUBLIC_MATOMO_SITE_ID: "7" };
const SITE = "https://openehr-explorer.dev";
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".png": "image/png",
};
const RELEASE = {
  tag_name: "v1.0.0",
  assets: ["_universal.dmg", "_x64-setup.exe", "_amd64.deb"].map((suffix) => ({
    name: `openEHR.Explorer_1.0.0${suffix}`,
    size: 1,
    browser_download_url: `https://github.com/platzhersh/openehr-explorer/releases/download/v1.0.0/openEHR.Explorer_1.0.0${suffix}`,
  })),
};
// Stands in for Microsoft's badge: like the real one, its button is in a shadow root.
const BADGE_STUB = `customElements.define("ms-store-badge", class extends HTMLElement {
  constructor() { super(); this.attachShadow({ mode: "open" }).innerHTML = "<button>Get it from Microsoft</button>"; }
});`;

let browser;
before(async () => {
  // Full paths, so nothing is looked up in PATH.
  const astro = join(WEBSITE, "node_modules/astro/bin/astro.mjs");
  execFileSync(process.execPath, [astro, "build"], { cwd: WEBSITE, env: { ...process.env, ...MATOMO }, stdio: "pipe" });
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    args: ["--host-resolver-rules=MAP * ~NOTFOUND"],
  });
});
after(() => browser?.close());

const isMatomo = (url) => /matomo|piwik/i.test(new URL(url).host + new URL(url).pathname);

/** A fresh browser profile that records every request addressed to Matomo. */
async function visitor(t, { initScript, site = SITE } = {}) {
  const context = await browser.newContext();
  t.after(() => context.close());
  if (initScript) await context.addInitScript(initScript);
  // There is no app to open, and after trying, headless Chromium ignores the next
  // navigation. Cancelling the hand-off leaves the site's click listeners as they are.
  await context.addInitScript(() => {
    addEventListener("click", (e) => {
      if (e.target.closest?.('a[href^="openehr-explorer:"]')) e.preventDefault();
    });
  });
  const matomo = [];
  const errors = [];
  context.on("page", (p) => p.on("pageerror", (e) => errors.push(e)));

  await context.route("**/*", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    if (isMatomo(request.url())) {
      matomo.push({
        url: request.url(),
        headers: await request.allHeaders(),
        body: request.postData() ?? "",
      });
      return route.fulfill({ status: 204 });
    }
    if (url.origin === site) {
      const path = url.pathname === "/" ? "/index.html" : url.pathname;
      try {
        const body = await readFile(join(DIST, path));
        return route.fulfill({ body, contentType: TYPES[extname(path)] ?? "application/octet-stream" });
      } catch {
        return route.fulfill({ status: 404 });
      }
    }
    if (url.host === "api.github.com") return route.fulfill({ json: RELEASE });
    if (url.host === "get.microsoft.com") {
      return route.fulfill({
        body: BADGE_STUB,
        contentType: "text/javascript",
        headers: { "access-control-allow-origin": "*" },
      });
    }
    // Links that leave the site land on an empty page.
    if (request.isNavigationRequest()) return route.fulfill({ body: "", contentType: "text/html" });
    return route.abort();
  });

  const page = await context.newPage();
  return { context, page, matomo, errors, site };
}

/** The parameters of each recorded request, in order. */
const hits = (matomo) => matomo.map((r) => Object.fromEntries(new URLSearchParams(r.body || new URL(r.url).search)));
const events = (matomo) =>
  hits(matomo)
    .filter((h) => h.e_c)
    .map((h) => [h.e_c, h.e_a, h.e_n].filter(Boolean));
const pageViews = (matomo) => hits(matomo).filter((h) => !h.e_c);

async function until(check, what) {
  const deadline = Date.now() + 5000;
  while (!check()) {
    if (Date.now() > deadline) assert.fail(`timed out waiting for ${what}`);
    await new Promise((ok) => setTimeout(ok, 20));
  }
}

/** For asserting that nothing is sent: long enough for a send to show up. */
const settle = (page) => page.waitForTimeout(500);

/** Everything a request carries, with URL encoding undone as often as it was applied. */
function contents(request) {
  let text = `${request.url}\n${JSON.stringify(request.headers)}\n${request.body}`.replaceAll("+", " ");
  for (let i = 0; i < 3; i++) {
    text = text.replace(/(%[0-9a-f]{2})+/gi, (run) => {
      try {
        return decodeURIComponent(run);
      } catch {
        return run;
      }
    });
  }
  return text.toLowerCase();
}

// Every shared value carries this marker, so one search covers all of them.
const MARK = "zzsecret";
const AQL = `SELECT c FROM EHR e CONTAINS COMPOSITION c WHERE c/name/value = '${MARK}aql'`;
const TITLE = `${MARK}title ward 7`;
const TEMPLATE = `${MARK}template.v1`;
const PAYLOAD = `z.${deflateRawSync(JSON.stringify({ q: AQL, n: TITLE, t: TEMPLATE })).toString("base64url")}`;
const openPage = (params) => `/open.html?${new URLSearchParams(params)}`;

const SHARED_LINKS = [
  {
    name: "open.html with a query",
    path: openPage({ action: "open-query", aql: AQL, title: TITLE, template: TEMPLATE, src: "badge" }),
    tracked: `${SITE}/open.html?src=badge`,
    event: ["Open in app", "open-query", "badge"],
  },
  {
    name: "open.html with a server URL",
    path: openPage({ action: "add-server", url: `https://${MARK}host.example/ehrbase`, name: TITLE }),
    tracked: `${SITE}/open.html`,
    event: ["Open in app", "add-server"],
  },
  {
    name: "open.html with a query collection",
    path: openPage({ action: "open-collection", url: `https://example.org/${MARK}.json` }),
    tracked: `${SITE}/open.html`,
    event: ["Open in app", "open-collection"],
  },
  {
    name: "q.html with a query after #",
    path: `/q.html#${PAYLOAD}`,
    tracked: `${SITE}/q.html`,
    event: ["Open in app", "open-query", "share"],
  },
];

describe("shared content never reaches Matomo", () => {
  for (const link of SHARED_LINKS) {
    it(link.name, async (t) => {
      const { page, matomo, errors } = await visitor(t);
      await page.goto(SITE + link.path);
      await until(() => matomo.length === 1, "the page view");

      await page.locator("#open-app").click();
      await until(() => matomo.length === 2, "the Open in app event");

      // On to another page: the browser now hands it the full address as referrer.
      await page.getByRole("navigation", { name: "Main navigation" }).getByRole("link", { name: "Docs" }).click();
      await page.waitForURL(`${SITE}/docs.html`);
      await until(() => matomo.length === 3, "the next page view");
      const referrer = await page.evaluate(() => document.referrer);
      assert.equal(referrer, SITE + link.path.split("#")[0], "the test needs a referrer worth cleaning");

      assert.deepEqual(events(matomo), [link.event]);
      for (const request of matomo) assert.equal(request.url, "https://matomo.test/matomo.php");
      for (const hit of hits(matomo)) assert.equal(hit.idsite, "7");
      assert.deepEqual(
        pageViews(matomo).map((h) => [h.url, h.urlref]),
        [
          [link.tracked, ""],
          [`${SITE}/docs.html`, link.tracked.split("?")[0]],
        ],
      );
      for (const request of matomo) {
        const sent = contents(request);
        assert.ok(!sent.includes(MARK), `shared content in: ${sent}`);
        assert.ok(!sent.includes(PAYLOAD.toLowerCase()), `share payload in: ${sent}`);
      }
      assert.deepEqual(errors, []);
    });
  }
});

/** Loads a page and clicks a link that would be tracked. */
async function browse({ page, site }) {
  await page.goto(`${site}/docs.html`);
  await page.getByRole("link", { name: "GitHub Releases" }).first().click();
  await settle(page);
}

describe("nothing is sent", () => {
  it("control: the same visit is counted otherwise", async (t) => {
    const v = await visitor(t);
    await browse(v);
    assert.equal(pageViews(v.matomo).length, 1);
    // Sent while the browser was already leaving the page.
    assert.deepEqual(events(v.matomo), [["GitHub", "releases"]]);
  });

  for (const [name, options] of [
    ["with Do Not Track", { initScript: 'Object.defineProperty(navigator, "doNotTrack", { get: () => "1" })' }],
    [
      "with Global Privacy Control",
      { initScript: 'Object.defineProperty(navigator, "globalPrivacyControl", { get: () => true })' },
    ],
    ["from a preview host", { site: "https://preview.example" }],
    ["from localhost", { site: "http://localhost:4321" }],
  ]) {
    it(name, async (t) => {
      const v = await visitor(t, options);
      await browse(v);
      assert.deepEqual(v.matomo, []);
      assert.deepEqual(v.errors, []);
    });
  }

  it("after opting out, until opting back in", async (t) => {
    const v = await visitor(t);
    await v.page.goto(`${SITE}/privacy.html`);
    await until(() => v.matomo.length === 1, "the page view before opting out");

    await v.page.getByRole("button", { name: "Don't count my visits" }).click();
    // A tracked link on the page where the choice was made, then further pages.
    await v.page.locator('a[href^="https://github.com/platzhersh/openehr-explorer"]').first().click();
    await browse(v);
    assert.equal(v.matomo.length, 1);

    await v.page.goto(`${SITE}/privacy.html`);
    await v.page.getByRole("button", { name: "Count my visits again" }).click();
    await v.page.goto(`${SITE}/compare.html`);
    await until(() => v.matomo.length === 2, "the page view after opting back in");
  });
});

describe("the opt-out button", () => {
  for (const [name, options, message] of [
    ["says counting resumes", {}, /counted from the next page on/],
    [
      "says Do Not Track still applies",
      { initScript: 'Object.defineProperty(navigator, "doNotTrack", { get: () => "1" })' },
      /still aren't counted/,
    ],
  ]) {
    it(name, async (t) => {
      const v = await visitor(t, options);
      await v.page.goto(`${SITE}/privacy.html`);
      await v.page.getByRole("button", { name: "Don't count my visits" }).click();
      await v.page.getByRole("button", { name: "Count my visits again" }).click();
      assert.match(await v.page.locator("#analytics-status").innerText(), message);
    });
  }
});

describe("what is sent", () => {
  it("carries and sets no cookies", async (t) => {
    const v = await visitor(t);
    // A cookie Matomo could have left behind (say, its own opt-out cookie).
    await v.context.addCookies([
      { name: "seeded", value: "1", domain: ".matomo.test", path: "/", secure: true, sameSite: "None" },
    ]);
    await browse(v);
    await v.page.goto(`${SITE}/index.html`);
    await until(() => v.matomo.length === 3, "the requests");
    assert.deepEqual(
      (await v.context.cookies()).map((c) => c.name),
      ["seeded"],
    );
    assert.equal(await v.page.evaluate(() => document.cookie), "");
    for (const request of v.matomo) assert.equal(request.headers.cookie, undefined);
  });

  it("counts a click on the Microsoft Store badge once", async (t) => {
    const v = await visitor(t);
    await v.page.goto(`${SITE}/index.html`);
    await v.page.getByRole("tab", { name: "Windows" }).click();
    await v.page.locator("ms-store-badge").getByRole("button").click();
    await until(() => events(v.matomo).length > 0, "the install event");
    await settle(v.page);
    assert.deepEqual(events(v.matomo), [["Install", "windows", "microsoft-store"]]);
  });

  it("counts a download click and a copied install command", async (t) => {
    const v = await visitor(t);
    await v.page.goto(`${SITE}/index.html`);
    await v.page.getByRole("tab", { name: "macOS" }).click();
    await v.page.getByText("Prefer the terminal?").click();
    await v.page.locator(".code-copy-btn").click();
    await until(() => events(v.matomo).length === 1, "the copy event");
    await v.page.locator('a.btn-download[href$=".dmg"]').click();
    await until(() => events(v.matomo).length === 2, "the download event");
    assert.deepEqual(events(v.matomo), [
      ["Install", "macos", "homebrew"],
      ["Install", "macos", "dmg"],
    ]);
  });
});
