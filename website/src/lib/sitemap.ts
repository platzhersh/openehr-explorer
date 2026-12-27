// The pages of the site, for the generated sitemap.xml (ADR-0043). Guides are
// added from the content collection; every other page needs an entry here or in
// NOT_IN_SITEMAP (sitemap.test.ts fails otherwise).
export interface SitemapEntry {
  path: string;
  lastmod?: string;
  changefreq?: "weekly" | "monthly" | "yearly";
  priority?: string;
}

export const PAGES: SitemapEntry[] = [
  { path: "", lastmod: "2026-12-26", changefreq: "weekly", priority: "1.0" },
  { path: "docs.html", lastmod: "2026-12-26", changefreq: "monthly", priority: "0.8" },
  { path: "guides.html", changefreq: "weekly", priority: "0.7" },
  { path: "editor.html", lastmod: "2026-12-27", changefreq: "monthly", priority: "0.7" },
  { path: "compare.html", lastmod: "2026-08-26", changefreq: "monthly", priority: "0.7" },
  { path: "brand-kit.html", lastmod: "2026-08-07", changefreq: "yearly", priority: "0.3" },
  { path: "privacy.html", lastmod: "2026-10-11", changefreq: "yearly", priority: "0.3" },
];

/** Targets of shared links, not content to be found by search. */
export const NOT_IN_SITEMAP = ["open.html", "q.html"];

const escapeXml = (s: string) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

export function sitemapXml(site: string, entries: SitemapEntry[]): string {
  const urls = entries.map((e) => {
    const fields = [
      `<loc>${escapeXml(new URL(e.path, site).href)}</loc>`,
      e.lastmod && `<lastmod>${e.lastmod}</lastmod>`,
      e.changefreq && `<changefreq>${e.changefreq}</changefreq>`,
      e.priority && `<priority>${e.priority}</priority>`,
    ].filter(Boolean);
    const body = fields.map((f) => "    " + f).join("\n");
    return `  <url>\n${body}\n  </url>`;
  });
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join("\n")}\n</urlset>\n`;
}
