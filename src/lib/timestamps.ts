const DATE_ONLY = /^\d{4}-\d{2}-\d{2}$/;
const DATE_TIME = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/;

/** Parses a full ISO 8601 date-time; `null` for anything else (including
 *  openEHR partial dates), which callers then show unchanged. */
function parseDateTime(value: string): Date | null {
  if (!DATE_TIME.test(value)) return null;
  // Engines only guarantee millisecond precision and a `+hh:mm` offset.
  const normalized = value
    .replace(/\[[^[\]]*\]$/, "")
    .replace(/(\.\d{3})\d+/, "$1")
    .replace(/([+-]\d{2})(\d{2})$/, "$1:$2");
  const date = new Date(normalized);
  return Number.isNaN(date.getTime()) ? null : date;
}

/** A readable form of an ISO date or date-time, in the viewer's time zone.
 *  `null` when the value isn't one. */
export function readableTimestamp(
  value: string,
  { seconds = false, locale }: { seconds?: boolean; locale?: string } = {},
): string | null {
  if (DATE_ONLY.test(value)) {
    const date = new Date(`${value}T00:00:00Z`);
    if (Number.isNaN(date.getTime())) return null;
    // A date has no time zone; formatting in UTC keeps the day from shifting.
    return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" }).format(date);
  }
  const date = parseDateTime(value);
  if (!date) return null;
  return new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: seconds ? "medium" : "short",
  }).format(date);
}

/** The `YYYY-MM-DD` day a timestamp falls on as displayed (viewer's time
 *  zone), so date filters agree with what is on screen. */
export function localDay(value: string): string {
  const date = parseDateTime(value);
  if (!date) return value.slice(0, 10);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}
