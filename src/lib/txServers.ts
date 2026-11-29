// Terminology server registry helpers (OEH-152). Server data comes from the
// Rust `list_tx_servers` command (HL7 registry, cached, bundled fallback).

export interface TxServer {
  name: string;
  url: string;
  fhir_version: string;
  registry_code: string;
  registry_name: string;
  access_info: string | null;
  requires_auth: boolean;
  authoritative: string[];
}

export interface TxServerList {
  servers: TxServer[];
  source: "network" | "cache" | "bundled";
  fetched_at: number;
}

/** Extra search words per registry, so "swiss" finds the HL7 Switzerland server. */
const REGISTRY_ALIASES: Record<string, string> = {
  "hl7-au": "australia",
  "hl7-ca": "canada",
  "hl7-fr": "france",
  "hl7-be": "belgium",
  "hl7-eu": "europe european",
  "hl7-ch": "swiss switzerland suisse schweiz svizzera",
  "tehik-ee": "estonia",
  "hl7-cl": "chile",
  "hl7-nordics": "nordic sweden norway denmark finland",
  "hl7-de": "germany german deutschland",
  "hl7-cz": "czech",
  "hl7-kr": "korea",
  "hl7-nz": "new zealand",
  "tw-caty": "taiwan",
};

function haystack(s: TxServer): string {
  return [s.name, s.url, s.registry_name, s.registry_code, REGISTRY_ALIASES[s.registry_code] ?? ""]
    .join(" ")
    .toLowerCase();
}

/** Every whitespace-separated term must appear in name, URL or registry. */
export function filterTxServers(servers: TxServer[], query: string): TxServer[] {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return servers;
  return servers.filter((s) => {
    const h = haystack(s);
    return terms.every((t) => h.includes(t));
  });
}

function normalizeUrl(u: string): string {
  let end = u.trim().length;
  const t = u.trim();
  while (end > 0 && t[end - 1] === "/") end--;
  return t.slice(0, end).toLowerCase();
}

export function sameUrl(a: string, b: string): boolean {
  return normalizeUrl(a) === normalizeUrl(b);
}
