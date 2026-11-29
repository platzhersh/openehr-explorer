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

// Scheme and host compare case-insensitively; userinfo, path, query and
// fragment keep their case (RFC 3986). Trailing slashes are ignored.
function normalizeUrl(u: string): string {
  let t = u.trim();
  while (t.endsWith("/")) t = t.slice(0, -1);
  const schemeEnd = t.indexOf("://");
  if (schemeEnd < 0) return t.toLowerCase();
  const rest = t.slice(schemeEnd + 3);
  const authorityEnd = rest.search(/[/?#]/);
  const authority = authorityEnd < 0 ? rest : rest.slice(0, authorityEnd);
  const tail = authorityEnd < 0 ? "" : rest.slice(authorityEnd);
  const at = authority.lastIndexOf("@");
  const userinfo = authority.slice(0, at + 1);
  const host = authority.slice(at + 1).toLowerCase();
  return `${t.slice(0, schemeEnd).toLowerCase()}://${userinfo}${host}${tail}`;
}

export function sameUrl(a: string, b: string): boolean {
  return normalizeUrl(a) === normalizeUrl(b);
}
