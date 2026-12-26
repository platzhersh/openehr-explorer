import rss from "@astrojs/rss";
import type { APIRoute } from "astro";
import { guidePath, publishedGuides } from "../lib/guides";

export const GET: APIRoute = async ({ site }) =>
  rss({
    title: "openEHR Explorer Guides",
    description: "Tutorials and articles on working with openEHR data.",
    site: site!,
    // Links are .html files; the default would append a slash.
    trailingSlash: false,
    customData: "<language>en</language>",
    items: (await publishedGuides()).map((guide) => ({
      title: guide.data.title,
      description: guide.data.description,
      pubDate: guide.data.pubDate,
      categories: guide.data.tags,
      link: `/${guidePath(guide)}`,
    })),
  });
