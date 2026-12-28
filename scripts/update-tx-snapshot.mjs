// Regenerates src-tauri/resources/tx-servers-snapshot.json: the bundled offline
// fallback for the terminology server picker (OEH-152). Combines the HL7 FHIR
// terminology server master registry and all its sub-registries.
//
//   NODE_USE_ENV_PROXY=1 node scripts/update-tx-snapshot.mjs   (proxy optional)
import { writeFileSync } from "node:fs";

const MASTER = "https://raw.githubusercontent.com/FHIR/ig-registry/master/tx-servers.json";
const OUT = new URL("../src-tauri/resources/tx-servers-snapshot.json", import.meta.url);

async function getJson(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  return res.json();
}

const master = await getJson(MASTER);
const registries = await Promise.all(
  master.registries.map(async (r) => {
    const doc = await getJson(r.url);
    return {
      code: r.code,
      name: r.name,
      servers: (doc.servers ?? []).map((s) => ({
        name: s.name,
        access_info: s.access_info ?? null,
        authoritative: s.authoritative ?? [],
        fhirVersions: (s.fhirVersions ?? []).map((v) => ({ version: v.version, url: v.url })),
      })),
    };
  }),
);
const snapshot = { fetched_at: Math.floor(Date.now() / 1000), registries };
writeFileSync(OUT, JSON.stringify(snapshot, null, 1) + "\n");
console.log(`Wrote ${registries.reduce((n, r) => n + r.servers.length, 0)} servers from ${registries.length} registries`);
