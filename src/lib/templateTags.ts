/**
 * Splits a tag filter into the criteria Better ANDs together. `&` separates
 * criteria; `|` inside one means either and is left for the server, so
 * `ward:icu|ward:er & wound` reads as (ICU or ER) and wound. Tag values may
 * contain spaces.
 */
export function parseTagFilter(input: string): string[] {
  return input
    .split("&")
    .map((criterion) =>
      criterion
        .split("|")
        .map((alternative) => alternative.trim())
        .filter(Boolean)
        .join("|"),
    )
    .filter(Boolean);
}
