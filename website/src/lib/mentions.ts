// Where openEHR Explorer has been featured. Drives the landing page's
// "As seen in" section; to add a mention, add one entry to `mentions`.
// Entries without a `url` render as a muted, non-clickable placeholder.

export const DISCOURSE_ANNOUNCEMENT_URL =
  "https://discourse.openehr.org/t/openehr-explorer-a-cross-platform-desktop-cdr-browser-macos-windows-linux/17229";
export const DEVELOPER_LISTING_URL =
  "https://developer.openehr.org/tooling/query-tools/#openehr-explorer";

export interface Mention {
  /** Source, shown as the wordmark (or the logo's alt text). */
  name: string;
  /** Short caption under the card, e.g. "Release announcement". */
  note?: string;
  /** Omit for a "coming soon" placeholder. */
  url?: string;
  /** Path under the site base, e.g. "assets/mentions/x.svg". Wordmark text is used when absent. */
  logo?: string;
  /** ISO date (YYYY-MM-DD); dated entries sort newest first. */
  date?: string;
}

export const mentions: Mention[] = [
  { name: "openEHR Discourse", note: "Release announcement", url: DISCOURSE_ANNOUNCEMENT_URL },
  { name: "openEHR Developer", note: "Listed under Query tools", url: DEVELOPER_LISTING_URL },
  { name: "openEHR blog", note: "Coming soon" },
];

/** Newest first; dated entries before undated ones, placeholders (no url) last. Input order is kept otherwise. */
export function sortMentions(list: Mention[]): Mention[] {
  const rank = (m: Mention) => (m.url ? 0 : 1);
  return list
    .map((m, i) => ({ m, i }))
    .sort(
      (a, b) =>
        rank(a.m) - rank(b.m) || (b.m.date ?? "").localeCompare(a.m.date ?? "") || a.i - b.i,
    )
    .map(({ m }) => m);
}
