import { readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { NOT_IN_SITEMAP, PAGES, sitemapXml } from "./sitemap";

describe("sitemap", () => {
  it("knows every page of the site", () => {
    const files = readdirSync(fileURLToPath(new URL("../pages", import.meta.url)), { withFileTypes: true });
    const pages = files
      .filter((f) => f.isFile() && f.name.endsWith(".astro"))
      .map((f) => (f.name === "index.astro" ? "" : f.name.replace(/\.astro$/, ".html")));
    expect([...PAGES.map((p) => p.path), ...NOT_IN_SITEMAP].sort()).toEqual(pages.sort());
  });

  it("writes absolute, escaped URLs", () => {
    const xml = sitemapXml("https://example.test", [{ path: "" }, { path: "guides/a&b.html", lastmod: "2026-01-02" }]);
    expect(xml).toContain("<loc>https://example.test/</loc>");
    expect(xml).toContain("<loc>https://example.test/guides/a&amp;b.html</loc>");
    expect(xml).toContain("<lastmod>2026-01-02</lastmod>");
  });
});
