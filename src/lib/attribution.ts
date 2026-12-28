// Growth-loop attribution (OEH-178). Everything here maps untrusted input
// (a link's `src` tag, a typed answer) onto the small, fixed values ADR-0018
// allows in analytics props.

/** Placements we hand out; anything else a link claims is reported as "other". */
export const KNOWN_SOURCES = [
  "badge",
  "share",
  "readme",
  "docs",
  "vendor-docs",
  "course",
  "hackathon",
  "forum",
] as const;

export function normalizeSource(src: string | null): string {
  if (!src) return "none";
  return (KNOWN_SOURCES as readonly string[]).includes(src) ? src : "other";
}

export const HEARD_ABOUT_CHOICES = [
  { id: "github", label: "GitHub" },
  { id: "openehr_forum", label: "openEHR Discourse / forum" },
  { id: "openehr_org", label: "openEHR.org" },
  { id: "openehr_tools", label: "openEHR Developer Tool Listing" },
  { id: "vendor_docs", label: "A vendor's documentation" },
  { id: "course", label: "A course or training" },
  { id: "colleague", label: "A colleague or shared link" },
  { id: "search", label: "A web search" },
  { id: "other", label: "Somewhere else" },
] as const;

export type HeardAboutChannel = (typeof HEARD_ABOUT_CHOICES)[number]["id"];

export const MAX_OTHER_LENGTH = 80;

/** Props for `heard_about_us`, or `null` when nothing was chosen. */
export function heardAboutProps(
  channel: string | null,
  other: string,
): { channel: HeardAboutChannel; other?: string } | null {
  const choice = HEARD_ABOUT_CHOICES.find((c) => c.id === channel);
  if (!choice) return null;
  if (choice.id !== "other") return { channel: choice.id };
  const text = other.replace(/\s+/g, " ").trim().slice(0, MAX_OTHER_LENGTH);
  return text ? { channel: choice.id, other: text } : { channel: choice.id };
}
