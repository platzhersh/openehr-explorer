import type { ServerProfile } from "../stores/server";

type ServerType = ServerProfile["server_type"];

/**
 * Whether a stored query version can be deleted on this server type. The openEHR Query
 * API defines no DELETE, so it is a vendor admin route (ADR-0030): EHRbase
 * `DELETE /rest/admin/query/{name}/{version}`, FerroEHR
 * `DELETE /rest/extensions/v1/admin/query/{name}/{version}`. Both need a version. Better
 * Platform and generic servers have no verified route, so nothing is offered there.
 */
export function supportsStoredQueryDelete(
  serverType: ServerType | undefined,
  version: string | null | undefined,
): boolean {
  return Boolean(version) && (serverType === "ehrbase" || serverType === "ferro_ehr");
}
