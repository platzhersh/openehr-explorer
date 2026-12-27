import { getCollection, type CollectionEntry } from "astro:content";

export type Guide = CollectionEntry<"guides">;

/**
 * Every list and page of guides goes through here, so a draft can't show up in
 * one of them only. `npm run dev` includes drafts, for previewing.
 */
export async function publishedGuides(): Promise<Guide[]> {
  const guides = await getCollection("guides", ({ data }) => import.meta.env.DEV || !data.draft);
  // A guide's file name is its URL. Without this, a subfolder fails the build
  // with "Missing parameter: slug", which doesn't say which file or why.
  const nested = guides.find((guide) => guide.id.includes("/"));
  if (nested) {
    throw new Error(`Guide "${nested.id}" is in a subfolder. Move it directly into src/content/guides/.`);
  }
  return guides.sort((a, b) => b.data.pubDate.getTime() - a.data.pubDate.getTime());
}

export const guidePath = (guide: Guide) => `guides/${guide.id}.html`;

export const formatDate = (date: Date) =>
  date.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
