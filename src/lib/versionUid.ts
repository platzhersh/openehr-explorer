/**
 * The version an update or delete is based on. A route can name a composition
 * by its bare object id (the page opened after creating one does), but openEHR
 * requires a version uid there, so take it from the composition that was loaded
 * (OEH-211).
 */
export function precedingVersionUid(routeUid: string, composition: unknown): string {
  if (routeUid.includes("::")) return routeUid;
  const loaded = (composition as { uid?: { value?: unknown } } | null)?.uid?.value;
  return typeof loaded === "string" && loaded ? loaded : routeUid;
}
