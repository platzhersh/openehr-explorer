/** Display names for the ids stored in server profiles. */
export const SERVER_TYPE_LABELS: Record<string, string> = {
  ehrbase: "EHRBase",
  better_platform: "Better Platform",
  ferro_ehr: "FerroEHR",
  generic: "Generic openEHR REST",
};

export function serverTypeLabel(serverType: string): string {
  return SERVER_TYPE_LABELS[serverType] ?? serverType;
}

export const AUTH_TYPE_LABELS: Record<string, string> = {
  none: "No auth",
  basic: "Basic Auth",
  bearer: "Bearer Token",
};
