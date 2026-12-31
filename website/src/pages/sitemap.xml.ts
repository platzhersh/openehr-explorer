import type { APIRoute } from "astro";
import { guidePath, publishedGuides } from "../lib/guides";
import { PAGES, sitemapXml } from "../lib/sitemap";

export const GET: APIRoute = async ({ site }) => {
  const guides = (await publishedGuides()).map((guide) => ({
    path: guidePath(guide),
    lastmod: (guide.data.updatedDate ?? guide.data.pubDate).toISOString().slice(0, 10),
    changefreq: "monthly" as const,
    priority: "0.6",
  }));
  return new Response(sitemapXml(site!.href, [...PAGES, ...guides]), {
    headers: { "Content-Type": "application/xml; charset=utf-8" },
  });
};
