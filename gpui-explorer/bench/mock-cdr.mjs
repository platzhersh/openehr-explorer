// Minimal EHRBase-like openEHR server for testing the GPUI PoC's network layer (no real CDR available in CI/sandbox).
// Also records Aptabase events at /api/v0/events so analytics can be verified without any external service.
// usage: node mock-cdr.mjs <port> <logfile> [ehrCount=2500]
// Behaviours mirrored from EHRBase: Basic auth, ORDER BY on EHR attributes rejected (set MOCK_ACCEPT_ORDER=1 to allow).
import http from "node:http";
import fs from "node:fs";

const [port = "18080", logfile = "/dev/null", ehrCount = "2500"] = process.argv.slice(2);
const N = Number(ehrCount);
const AUTH = "Basic " + Buffer.from("ehrbase-user:ehrbase-password").toString("base64");
const log = (o) => fs.appendFileSync(logfile, JSON.stringify(o) + "\n");

const uuid = (i) => {
  const h = (n) => (n >>> 0).toString(16).padStart(8, "0");
  return `${h(i * 2654435761)}-1c1b-4b0a-9d1e-${h(i * 40503).padStart(8, "0")}${(i % 65536).toString(16).padStart(4, "0")}`;
};
const created = (i) => `2026-${String(1 + (i % 11)).padStart(2, "0")}-${String(1 + (i % 28)).padStart(2, "0")}T10:${String(i % 60).padStart(2, "0")}:00Z`;

// Per-EHR attributes used by search/sort/directory: subject on even indexes, alternate system every 5th, etc.
const subjectOf = (i) => (i % 2 === 0 ? `P-${10000 + (i % 500)}` : null);
const systemOf = (i) => (i % 5 === 0 ? "other.example.org" : "hospital.example.org");
const modifiableOf = (i) => i % 3 !== 0;
const hasDirectory = (i) => i % 4 === 0;
const ALL = Array.from({ length: N }, (_, i) => ({ i, id: uuid(i), created: created(i) }));
const BY_ID = new Map(ALL.map((e) => [e.id, e.i]));

const TEMPLATES = [
  { template_id: "vital_signs.v1", concept: "Vital Signs", archetype_id: "openEHR-EHR-COMPOSITION.encounter.v1" },
  { template_id: "IDCR - Problem List.v1", concept: "Problem List", archetype_id: "openEHR-EHR-COMPOSITION.problem_list.v1" },
  { template_id: "IDCR - Medication List.v1", concept: "Medication List", archetype_id: "openEHR-EHR-COMPOSITION.medication_list.v1" },
];
const leaf = (id, name, rmType, aqlPath) => ({ id, name, rmType, aqlPath, children: [] });
const WEB_TEMPLATE = (id) => ({
  templateId: id,
  tree: {
    id: "vital_signs", name: "Vital Signs", rmType: "COMPOSITION", aqlPath: "",
    children: [
      { id: "context", name: "Context", rmType: "EVENT_CONTEXT", aqlPath: "/context", children: [leaf("start_time", "Start time", "DV_DATE_TIME", "/context/start_time"), leaf("setting", "Setting", "DV_CODED_TEXT", "/context/setting")] },
      { id: "vital_signs", name: "Vital Signs", rmType: "OBSERVATION", aqlPath: "/content[openEHR-EHR-OBSERVATION.vital_signs.v2]",
        children: ["Systolic", "Diastolic", "Pulse/Heart rate", "Respiration rate", "SpO2", "Body temperature"].map((n, k) => leaf(n.toLowerCase(), n, "DV_QUANTITY", `.../items[at000${4 + k}]/value`)) },
    ],
  },
});

const EHR_LIST_RE = /SELECT e\/ehr_id\/value, e\/time_created\/value, e\/system_id\/value FROM EHR e/i;
const ORDER_COL = { time_created: 1, ehr_id: 0, system_id: 2 };

function ehrList(ob, offset, limit) {
  let rows = ALL.map((e) => [e.id, e.created, systemOf(e.i)]);
  if (ob) {
    const col = ORDER_COL[ob[1].toLowerCase()];
    const sign = ob[2].toUpperCase() === "DESC" ? -1 : 1;
    rows.sort((a, b) => sign * String(a[col]).localeCompare(String(b[col])) || String(a[0]).localeCompare(String(b[0])));
  }
  rows = rows.slice(offset, offset + limit);
  return [200, { columns: [{ name: "#0", path: "e/ehr_id/value" }, { name: "#1", path: "e/time_created/value" }, { name: "#2", path: "e/system_id/value" }], rows }];
}

// Each predicate narrows the EHR list when its pattern occurs in the query.
const SEARCH_FILTERS = [
  [/\/subject\/external_ref\/id\/value LIKE '%(.*?)%'/i, (e, m) => (subjectOf(e.i) ?? "").includes(m[1].replaceAll("''", "'"))],
  [/external_ref\/namespace = '(.*?)'/i, (e, m) => subjectOf(e.i) !== null && m[1] === "nhs"],
  [/e\/system_id\/value = '(.*?)'/i, (e, m) => systemOf(e.i) === m[1]],
  [/is_modifiable = (true|false)/i, (e, m) => modifiableOf(e.i) === (m[1] === "true")],
  [/e\/ehr_id\/value = '([0-9a-f-]+)'/i, (e, m) => e.id === m[1]],
  [/CONTAINS COMPOSITION c/i, (e) => e.i % 7 === 0], // only some EHRs have compositions
];

function ehrSearch(q, offset, limit) {
  let list = ALL.slice();
  for (const [re, keep] of SEARCH_FILTERS) {
    const m = re.exec(q);
    if (m) list = list.filter((e) => keep(e, m));
  }
  const rows = list.slice(offset, offset + limit).map((e) => [e.id, e.created, subjectOf(e.i), subjectOf(e.i) === null ? null : "nhs", modifiableOf(e.i), true, systemOf(e.i)]);
  return [200, { columns: [], rows }];
}

function ehrCompositions(ehrId) {
  const rows = ehrId === uuid(0) ? [
    ["c1a2b3c4-0001::hospital.example.org::1", "Vital Signs", "vital_signs.v1", "Dr. A. Kessler", "2026-08-20T09:15:00Z"],
    ["c1a2b3c4-0002::hospital.example.org::1", "Problem List", "IDCR - Problem List.v1", "Dr. A. Kessler", "2026-08-18T13:42:10Z"],
    ["c1a2b3c4-0003::hospital.example.org::1", "Medication List", "IDCR - Medication List.v1", "Dr. R. Okafor", "2026-08-12T10:03:44Z"],
  ] : [];
  return [200, { columns: [], rows }];
}

function genericRows(n) {
  const rows = Array.from({ length: n }, (_, i) => [uuid(i), 100 + (i % 60), 60 + (i % 40), created(i), i % 7 === 0 ? null : { magnitude: 1.5, units: "kg" }]);
  return [200, { columns: [{ name: "ehr_id", path: "/ehr_id/value" }, { name: "systolic", path: "/systolic" }, { name: "diastolic", path: "/diastolic" }, { name: "time", path: "/t" }, { name: "weight", path: "/w" }], rows }];
}

function aql(q) {
  const limit = Number(/LIMIT\s+(\d+)/i.exec(q)?.[1] ?? 50);
  const offset = Number(/OFFSET\s+(\d+)/i.exec(q)?.[1] ?? 0);
  const ob = /ORDER BY e\/(time_created|ehr_id|system_id)\/value (ASC|DESC)/i.exec(q);
  if (ob && !process.env.MOCK_ACCEPT_ORDER) {
    return [400, { error: "Bad Request", message: "AQL ORDER_BY on EHR attributes is not implemented" }];
  }
  if (EHR_LIST_RE.test(q)) return ehrList(ob, offset, limit);
  // Search: "... AS subject_id, ... AS subject_namespace, ... AS modifiable, ... AS queryable, ... AS system_id FROM EHR e CONTAINS ..."
  if (/AS subject_id/i.test(q) && /FROM EHR e CONTAINS (EHR_STATUS s|COMPOSITION c)/i.test(q)) return ehrSearch(q, offset, limit);
  const m = /ehr_id\/value='([0-9a-f-]+)'/i.exec(q);
  if (m) return ehrCompositions(m[1]);
  return genericRows(limit);
}

const R = "/rest/openehr/v1";
const COMPOSITION_FLAT = { "vital_signs/context/start_time": "2026-08-20T09:15:00Z", "vital_signs/vital_signs/systolic|magnitude": 128, "vital_signs/vital_signs/systolic|unit": "mm[Hg]", "vital_signs/composer|name": "Dr. A. Kessler",
  "vital_signs/vital_signs/any_event:0/comment": "Wide on purpose, so horizontal scrolling can be tried: patient seated, left arm, cuff size large adult, measured after five minutes of rest, second reading taken after the first was discarded because of movement" };

function compositionJson(uid) {
  return { _type: "COMPOSITION", name: { _type: "DV_TEXT", value: "Vital Signs" }, uid: { _type: "OBJECT_VERSION_ID", value: decodeURIComponent(uid) }, archetype_details: { template_id: { value: "vital_signs.v1" } }, composer: { _type: "PARTY_IDENTIFIED", name: "Dr. A. Kessler" },
    content: [{ _type: "OBSERVATION", name: { value: "Vital Signs" }, data: { events: [{ data: { items: [{ name: { value: "Systolic" }, value: { magnitude: 128, units: "mm[Hg]" } }] } }] } }] };
}

// MOCK_XML=1: /rest/status answers in XML like a real EHRBase does without `Accept: application/json`.
const STATUS_XML = '<?xml version="1.0" encoding="UTF-8"?><status><ehrbase_version>2.7.0</ehrbase_version><!-- demo --><components><component name="db" ok="true"/><component name="cache" note="fish &amp; chips">warm</component></components></status>';
// MOCK_HTML=1: the templates endpoint answers with an HTML error page, like a proxy/servlet container would.
const ERROR_HTML = '<!DOCTYPE html>\n<html lang="en">\n<head><title>Error 502</title><style>body{color:#333}</style></head>\n<body class="err" data-code="502">\n<!-- upstream down -->\n<h1>Bad Gateway</h1><p>The upstream server is <b>unavailable</b> &mdash; try again.</p>\n</body>\n</html>';

// Opt-in non-JSON responses (see above); undefined when no switch applies.
function altFormats(path) {
  if (process.env.MOCK_XML && path === "/rest/status") return [200, { __raw: STATUS_XML, type: "application/xml" }];
  if (process.env.MOCK_HTML && path === `${R}/definition/template/adl1.4`) return [502, { __raw: ERROR_HTML, type: "text/html" }];
  return undefined;
}

// EHR_STATUS edits made through PUT (If-Match = the current version uid), kept per EHR until the mock restarts.
const statusEdits = new Map();
function statusPut(req, ehr, body) {
  const edit = statusEdits.get(ehr);
  const current = `${ehr}::mock.example.org::${edit?.n ?? 2}`;
  if (!req.headers["if-match"]) return [428, { error: "If-Match header required" }];
  if (req.headers["if-match"].replaceAll('"', "") !== current) return [412, { error: `If-Match ${req.headers["if-match"]} does not match ${current}` }];
  const parsed = JSON.parse(body);
  statusEdits.set(ehr, { n: (edit?.n ?? 2) + 1, body: parsed });
  return [200, { ...parsed, uid: { _type: "OBJECT_VERSION_ID", value: `${ehr}::mock.example.org::${(edit?.n ?? 2) + 1}` } }];
}

// EHR_STATUS (latest + specific version) and its revision history.
function statusRoutes(req, path, get, body) {
  const pm = new RegExp(`^${R}/ehr/([^/]+)/ehr_status$`).exec(path);
  if (pm && req.method === "PUT") return statusPut(req, pm[1], body);
  if (!get) return null;
  const edited = pm && statusEdits.get(pm[1]);
  if (edited) return [200, { ...edited.body, uid: { _type: "OBJECT_VERSION_ID", value: `${pm[1]}::mock.example.org::${edited.n}` } }];
  const statusBody = (ehr, n, queryable) => ({ _type: "EHR_STATUS", archetype_node_id: "openEHR-EHR-EHR_STATUS.generic.v1", name: { _type: "DV_TEXT", value: "EHR Status" },
    uid: { _type: "OBJECT_VERSION_ID", value: `${ehr}::mock.example.org::${n}` },
    subject: { external_ref: { id: { _type: "HIER_OBJECT_ID", value: "patient-0042" }, namespace: "mock-ns", type: "PERSON" } },
    is_queryable: queryable, is_modifiable: false });
  const sm = new RegExp(`^${R}/ehr/([^/]+)/ehr_status(?:/([^/]+))?$`).exec(path);
  if (sm) {
    const n = sm[2] ? Number(sm[2].split("::").pop()) : 2;
    return [200, statusBody(sm[1], n, n !== 1)];
  }
  const hm = new RegExp(`^${R}/ehr/([^/]+)/versioned_ehr_status/revision_history$`).exec(path);
  if (!hm) return null;
  const ehr = hm[1];
  return [200, [
    { version_id: { value: `${ehr}::mock.example.org::2` }, preceding_version_uid: `${ehr}::mock.example.org::1`, audits: [{ change_type: { value: "modification" }, committer: { name: "Dr. A. Kessler" }, time_committed: { value: "2026-08-21T10:00:00Z" }, description: { value: "Made queryable" } }] },
    { version_id: { value: `${ehr}::mock.example.org::1` }, audits: [{ change_type: { value: "creation" }, committer: { name: "Dr. A. Kessler" }, time_committed: { value: "2026-08-20T09:15:00Z" } }] },
  ]];
}

// Writes + versions (used by the GPUI port): revision history, EHR create, composition/EHR delete (incl. EHRBase admin).
// Template admin APIs (delete: EHRBase + Better; retire/unretire: Better). Deleted templates disappear from the list; the
// template "IDCR - Problem List.v1" answers 409 ("still used") so the error path can be tried. Reset on restart.
const goneTemplates = new Set();
// OPT upload: POST /definition/template/adl1.4 (409 when the id exists) and EHRBase's admin PUT /rest/admin/template/{id} (replace).
function optTemplateId(xml) {
  return /<template_id>\s*<value>([^<]*)<\/value>/.exec(xml)?.[1]?.trim();
}
const optTemplates = (body, replace) => {
  const id = optTemplateId(body);
  if (!id) return [400, { error: "no template_id in the OPT" }];
  const known = TEMPLATES.find((t) => t.template_id === id);
  if (known && !replace) return [409, { error: `template ${id} already exists` }];
  if (!known && replace) return [404, { error: "no such template" }];
  if (!known) TEMPLATES.push({ template_id: id, concept: id.replace(/[._]/g, " "), archetype_id: "openEHR-EHR-COMPOSITION.uploaded.v1" });
  goneTemplates.delete(id);
  return [replace ? 200 : 201, { __raw: "", type: "application/json" }];
};
function templateUploadRoutes(req, path, body) {
  if (path === `${R}/definition/template/adl1.4` && req.method === "POST") return optTemplates(body, false);
  const m = /^\/rest\/admin\/template\/[^/]+$/.exec(path);
  return m && req.method === "PUT" ? optTemplates(body, true) : undefined;
}
function templateAdminRoutes(req, path) {
  const m = /^(?:\/rest\/admin\/template|\/admin\/rest\/v1\/templates)\/([^/]+)(?:\/(retire|unretire))?$/.exec(path);
  if (!m) return undefined;
  const id = decodeURIComponent(m[1]);
  if (!TEMPLATES.some((t) => t.template_id === id)) return [404, { error: "no such template" }];
  if (m[2] && req.method === "PUT") return [204, { __raw: "", type: "application/json" }];
  if (!m[2] && req.method === "DELETE") {
    if (id === "IDCR - Problem List.v1") return [409, { error: "template is in use" }];
    goneTemplates.add(id);
    return [204, { __raw: "", type: "application/json" }];
  }
  return [405, { error: "method not allowed" }];
}

// Better Platform template tags: GET /rest/v1/template?tags=a:1|a:2&tags=b (criteria ANDed, `|` = either; `name` alone matches any value)
// and GET /rest/v1/template/tags?templateId=X. 204 with no body when nothing matches, like Better.
const TEMPLATE_TAGS = { "vital_signs.v1": { ward: ["icu", "er"], type: ["observation"] }, "IDCR - Problem List.v1": { type: ["list"] }, "IDCR - Medication List.v1": { ward: ["icu"], type: ["list"] } };
function betterTemplateRoutes(req, path) {
  if (path !== "/rest/v1/template" && path !== "/rest/v1/template/tags") return undefined;
  const q = new URL(req.url, "http://x").searchParams;
  const nothing = [204, { __raw: "", type: "application/json" }];
  if (path.endsWith("/tags")) {
    const id = q.get("templateId");
    return TEMPLATE_TAGS[id] ? [200, { templates: [{ templateId: id, tags: TEMPLATE_TAGS[id] }] }] : nothing;
  }
  const crit = q.getAll("tags");
  const hit = (tags, alt) => { const [n, v] = alt.split(/:(.*)/s); return n in tags && (v === undefined || tags[n].includes(v)); };
  const out = Object.entries(TEMPLATE_TAGS).filter(([, tags]) => crit.every((c) => c.split("|").some((a) => hit(tags, a)))).map(([templateId, tags]) => ({ templateId, tags }));
  return out.length ? [200, { templates: out }] : nothing;
}

// Better Platform composition API (meta/restore): every composition starts "deleted" until it is restored (MOCK_BETTER=1 not needed,
// the routes only exist outside the openEHR root). In-memory state, reset on restart.
const restored = new Set();
function betterRoutes(req, path) {
  const bm = /^\/rest\/v1\/composition\/([^/]+)\/(meta|restore)$/.exec(path);
  if (!bm) return undefined;
  const base = bm[1].split("::")[0];
  if (bm[2] === "meta" && req.method === "GET") return restored.has(base)
    ? [200, { compositionUid: `${base}::mock.example.org::4`, deleted: false }]
    : [200, { compositionUid: `${base}::mock.example.org::3`, deleted: true }];
  if (bm[2] === "restore" && req.method === "PUT") { restored.add(base); return [200, { compositionUid: `${base}::mock.example.org::4` }]; }
  return [404, { error: "not found" }];
}

// Contributions: every version "N" of the EHR_STATUS, the DIRECTORY and the compositions was committed in contribution N, so
// versions with the same number group into one row. GET .../version/{uid} names the contribution, GET /contribution/{uid} describes it.
function contributionRoutes(req, path) {
  if (req.method !== "GET") return undefined;
  const vm = new RegExp(`^${R}/ehr/([^/]+)/versioned_(?:ehr_status|directory|composition/[^/]+)/version/([^/]+)$`).exec(path);
  if (vm) return [200, { contribution: { id: { value: `ctr-${vm[2].split("::").pop()}-${vm[1]}` } } }];
  const dm = new RegExp(`^${R}/ehr/([^/]+)/versioned_directory/revision_history$`).exec(path);
  if (dm) {
    const idx = BY_ID.get(dm[1]);
    if (idx === undefined || !hasDirectory(idx)) return [404, { error: "Not Found" }];
    const d = directoryState(dm[1]);
    return [200, d.versions.map((v) => ({ version_id: { value: `${dm[1]}::mock.example.org::${v.n}` }, audits: [{ change_type: { value: v.n === 1 ? "creation" : "modification" }, committer: { name: "Dr. A. Kessler" }, time_committed: { value: v.time } }] }))];
  }
  const cm = new RegExp(`^${R}/ehr/([^/]+)/contribution/ctr-(\\d+)-([^/]+)$`).exec(path);
  if (!cm) return undefined;
  const [, ehr, n] = cm;
  const versions = [{ id: { value: `${ehr}::mock.example.org::${n}` }, type: "EHR_STATUS" }];
  if (n === "1") versions.push({ id: { value: "c1a2b3c4-0001::hospital.example.org::1" }, type: "COMPOSITION" });
  return [200, { uid: { value: `ctr-${n}-${ehr}` }, versions, audit: { system_id: "mock.example.org", committer: { name: "Dr. A. Kessler" }, change_type: { value: n === "1" ? "creation" : "modification" }, time_committed: { value: n === "1" ? "2026-08-20T09:15:00Z" : "2026-08-21T10:00:00Z" }, description: { value: n === "1" ? "Initial commit" : "Corrected value" } } }];
}

// FHIR terminology server (`--terminology http://127.0.0.1:18080/fhir`).
const SNOMED = "http://snomed.info/sct";
const CONCEPTS = { "38341003": "Hypertensive disorder", "59621000": "Essential hypertension", "73211009": "Diabetes mellitus" };
const fhirParams = (...p) => [200, { resourceType: "Parameters", parameter: p }, "application/fhir+json"];

function fhirLookup(q) {
  const code = q.get("code");
  if (!CONCEPTS[code]) return [404, { resourceType: "OperationOutcome", issue: [{ diagnostics: `Unknown code ${code}` }] }];
  return fhirParams(
    { name: "display", valueString: CONCEPTS[code] },
    { name: "designation", part: [{ name: "language", valueCode: "de" }, { name: "value", valueString: `${CONCEPTS[code]} (de)` }] },
    { name: "property", part: [{ name: "code", valueCode: "inactive" }, { name: "value", valueBoolean: false }] },
  );
}

function fhirValidate(q) {
  const code = q.get("code");
  if (CONCEPTS[code]) return fhirParams({ name: "result", valueBoolean: true }, { name: "display", valueString: CONCEPTS[code] });
  return fhirParams({ name: "result", valueBoolean: false }, { name: "message", valueString: `Code ${code} not found in ${SNOMED}` });
}

const SUBSUMPTION = { "38341003>59621000": "subsumes", "59621000>38341003": "subsumed-by" };

function fhirSubsumes(q) {
  const [a, b] = [q.get("codeA"), q.get("codeB")];
  const outcome = a === b ? "equivalent" : (SUBSUMPTION[`${a}>${b}`] ?? "not-subsumed");
  return fhirParams({ name: "outcome", valueCode: outcome });
}

function fhirExpand(q) {
  const f = (q.get("filter") || "").toLowerCase();
  const contains = Object.entries(CONCEPTS).filter(([, d]) => d.toLowerCase().includes(f)).map(([code, display]) => ({ system: SNOMED, code, display }));
  return [200, { resourceType: "ValueSet", expansion: { total: contains.length, contains } }, "application/fhir+json"];
}

function fhirRoutes(req, path) {
  const m = /^\/fhir\/(CodeSystem|ValueSet)\/\$([a-z-]+)$/.exec(path);
  if (!m) return undefined;
  const q = new URL(req.url, "http://x").searchParams;
  const key = `${m[1]}/${m[2]}`;
  if (key === "CodeSystem/lookup") return fhirLookup(q);
  if (key === "CodeSystem/subsumes") return fhirSubsumes(q);
  if (m[2] === "validate-code") return fhirValidate(q);
  if (key === "ValueSet/expand") return fhirExpand(q);
  return undefined;
}

// Composition commits (FLAT): POST creates, PUT needs If-Match = the current version (412 otherwise). The stored FLAT is served back by GET.
const flatStore = new Map();
const versionOf = (uid) => Number(uid.split("::")[2] ?? 1);
const newComps = { n: 0 };

function commitReply(code, ehr, uid) {
  return [code, { __raw: "", type: "application/json", location: `http://127.0.0.1:${port}${R}/ehr/${ehr}/composition/${uid}` }];
}

function compositionCommitRoutes(req, path, body) {
  const coll = new RegExp(`^${R}/ehr/([^/]+)/composition$`).exec(path);
  if (coll && req.method === "POST") return commitCreate(req, coll[1], body);
  const one = new RegExp(`^${R}/ehr/([^/]+)/composition/([^/:]+)$`).exec(path);
  return one && req.method === "PUT" ? commitUpdate(req, one, body) : undefined;
}
function commitCreate(req, ehr, body) {
  if (!/flat/.test(req.headers["content-type"] || "")) return [415, { error: "FLAT media type expected" }];
  if (!req.headers["openehr-template-id"] || !new URL(req.url, "http://x").searchParams.get("templateId")) return [400, { error: "Template id is missing" }];
  const uid = `new-${++newComps.n}-0000-4000-8000-000000000000::mock.example.org::1`;
  flatStore.set(uid.split("::")[0], JSON.parse(body));
  return commitReply(201, ehr, uid);
}
function commitUpdate(req, one, body) {
  const ifMatch = (req.headers["if-match"] || "").replaceAll('"', "");
  if (!ifMatch) return [428, { error: "If-Match header required" }];
  const cur = flatVersions.get(one[2]) ?? versionOf(ifMatch); // the first edit of a seeded composition is accepted as is
  if (versionOf(ifMatch) !== cur) return [412, { error: `If-Match ${ifMatch} does not match version ${cur}` }];
  flatStore.set(one[2], JSON.parse(body));
  flatVersions.set(one[2], cur + 1);
  return commitReply(200, one[1], `${one[2]}::${ifMatch.split("::")[1] ?? "mock.example.org"}::${cur + 1}`);
}
const flatVersions = new Map();

// The self-contained route groups above, first match wins.
function vendorRoutes(req, path, get, body) {
  return compositionCommitRoutes(req, path, body) ?? templateUploadRoutes(req, path, body) ?? templateAdminRoutes(req, path) ?? betterTemplateRoutes(req, path) ?? betterRoutes(req, path) ?? contributionRoutes(req, path) ?? statusRoutes(req, path, get, body) ?? fhirRoutes(req, path) ?? undefined;
}

function writeRoutes(req, path, get, cm, body) {
  const vendor = vendorRoutes(req, path, get, body);
  if (vendor) return vendor;
  const vm = new RegExp(`^${R}/ehr/([^/]+)/versioned_composition/([^/]+)/revision_history$`).exec(path);
  if (vm && get) return [200, [
    { version_id: { value: `${vm[2]}::mock.example.org::2` }, preceding_version_uid: `${vm[2]}::mock.example.org::1`, audits: [{ change_type: { value: "modification" }, committer: { name: "Dr. A. Kessler" }, time_committed: { value: "2026-08-21T10:00:00Z" }, description: { value: "Corrected value" } }] },
    { version_id: { value: `${vm[2]}::mock.example.org::1` }, audits: [{ change_type: { value: "creation" }, committer: { name: "Dr. A. Kessler" }, time_committed: { value: "2026-08-20T09:15:00Z" } }] },
  ]];
  const ehrPut = new RegExp(`^${R}/ehr/([0-9a-f-]+)$`).exec(path);
  if (ehrPut && req.method === "PUT") return [201, { __raw: "", type: "application/json", location: `http://127.0.0.1:${port}${R}/ehr/${ehrPut[1]}` }];
  if (ehrPut && req.method === "DELETE") return [204, { __raw: "", type: "application/json" }];
  if (path === `${R}/ehr` && req.method === "POST") return [201, { __raw: "", type: "application/json", location: `http://127.0.0.1:${port}${R}/ehr/5f0c8d2e-aaaa-4bbb-8ccc-0123456789ab` }];
  if (cm && req.method === "DELETE") return [204, { __raw: "", type: "application/json" }];
  if (/^\/rest\/admin\/ehr\/[0-9a-f-]+$/.test(path) && req.method === "DELETE") return [204, { __raw: "", type: "application/json" }];
  return undefined;
}

// Template definition endpoints: OPT XML when asked for, Web Template JSON otherwise.
function exampleBody(id, q, via) {
  const fmt = q.get("format") || "FLAT";
  if (fmt === "XML") return [200, { __raw: `<?xml version="1.0"?><composition xmlns="http://schemas.openehr.org/v1"><name><value>${id}</value></name><composer><name>Example (${via}, ${q.get("detail_level") || "n/a"})</name></composer></composition>`, type: "application/xml" }];
  if (fmt === "FLAT") return [200, { "ctx/language": "en", "ctx/territory": "DE", "ctx/composer_name": `Example (${via}, ${q.get("detail_level") || "n/a"})`, [`${id.split(".")[0]}/vital_signs/systolic|magnitude`]: 120, [`${id.split(".")[0]}/vital_signs/systolic|unit`]: "mm[Hg]" }];
  return [200, { _type: "COMPOSITION", name: { value: id }, via, format: fmt, detail_level: q.get("detail_level") }];
}
function templateRoute(req, path) {
  // Example compositions: standard endpoint (404 with MOCK_NO_STD_EXAMPLE=1, like Better) and Better's own /rest/v1/template/{id}/example.
  const ex = new RegExp(`^${R}/definition/template/adl1.4/([^/]+)/example$`).exec(path);
  if (ex && !process.env.MOCK_NO_STD_EXAMPLE) return exampleBody(decodeURIComponent(ex[1]), new URL(req.url, "http://x").searchParams, "standard");
  const bex = /^\/rest\/v1\/template\/([^/]+)\/example$/.exec(path);
  if (bex) return exampleBody(decodeURIComponent(bex[1]), new URL(req.url, "http://x").searchParams, "better");
  if (ex) return [404, { error: "no standard example endpoint" }];
  if (path.startsWith(`${R}/definition/template/adl1.4/`) && /xml/.test(req.headers.accept || "")) return [200, { __raw: '<?xml version="1.0"?><template xmlns="http://schemas.openehr.org/v1"><description><original_author id="name">Dr. A. Kessler</original_author><original_author id="organisation">Mock Hospital</original_author><original_author id="email">kessler@example.org</original_author><original_author id="date">2025-03-19</original_author><other_contributors>J. Bucher (Reviewer), A. Lee</other_contributors><lifecycle_state>Initial</lifecycle_state><other_details id="licence">CC-BY-SA</other_details><other_details id="MD5-CAM-1.0.1">0b1daab37a9a6d809d5dcc875960cddf</other_details><other_details id="sem_ver">1.1.0</other_details><other_details id="original_namespace">org.example.mock</other_details><details><purpose>Records vital signs at an encounter</purpose></details></description><template_id><value>' + decodeURIComponent(path.split("/").pop()) + '</value></template_id><definition><rm_type_name>COMPOSITION</rm_type_name></definition></template>', type: "application/xml" }];
  if (path.startsWith(`${R}/definition/template/adl1.4/`)) return [200, WEB_TEMPLATE(decodeURIComponent(path.split("/").pop()))];
  return undefined;
}

// DIRECTORY of an EHR, kept per EHR until the mock restarts. The EHRs `hasDirectory` selects start with one; the others answer 404 until
// a POST creates it (409 when it exists). PUT needs `If-Match` = the current version uid (412 otherwise); DELETE needs `?version_uid=`.
const directories = new Map();
const defaultDirectory = () => ({ _type: "FOLDER", name: { value: "Patient Record" },
  items: [{ _type: "OBJECT_REF", id: { _type: "HIER_OBJECT_ID", value: "c1a2b3c4-0001::hospital.example.org::1" }, namespace: "local", type: "COMPOSITION" }],
  folders: [{ _type: "FOLDER", name: { value: "Visits" }, items: [{ _type: "OBJECT_REF", id: { _type: "HIER_OBJECT_ID", value: "c1a2b3c4-0002::hospital.example.org::1" }, namespace: "local", type: "COMPOSITION" }] }] });
// The seeded directory has two versions: 1 (no Visits folder, 2026-08-20) and 2 (current, 2026-08-21), so History and "At time" have something to show.
const seededDirectory = () => {
  const cur = defaultDirectory();
  const v1 = { ...cur, folders: [] };
  return { n: 2, folder: cur, versions: [{ n: 1, folder: v1, time: "2026-08-20T09:15:02Z" }, { n: 2, folder: cur, time: "2026-08-21T10:00:00Z" }] };
};
function directoryState(ehr) {
  const idx = BY_ID.get(ehr);
  if (idx === undefined) return undefined;
  if (!directories.has(ehr) && hasDirectory(idx) && !directories.has(`${ehr}#deleted`)) directories.set(ehr, seededDirectory());
  return directories.get(ehr) ?? null;
}
const directoryBody = (ehr, d) => ({ ...d.folder, uid: { _type: "OBJECT_VERSION_ID", value: `${ehr}::mock.example.org::${d.n}` } });
// GET /directory/{version uid} or GET /directory?version_at_time=… (undefined = not such a request).
function directoryVersionRoute(req, path) {
  const vm = new RegExp(`^${R}/ehr/([^/]+)/directory/([^/]+)$`).exec(path);
  const at = new URL(req.url, "http://x").searchParams.get("version_at_time");
  const ehr = (vm ?? new RegExp(`^${R}/ehr/([^/]+)/directory$`).exec(path))?.[1];
  if (!ehr || !(vm || at)) return undefined;
  const d = directoryState(ehr);
  const wanted = vm && decodeURIComponent(vm[2]);
  const hit = d && (vm ? d.versions.find((v) => `${ehr}::mock.example.org::${v.n}` === wanted) : [...d.versions].reverse().find((v) => v.time <= at));
  return hit ? [200, directoryBody(ehr, { n: hit.n, folder: hit.folder })] : [404, { error: "Not Found" }];
}
function directoryRoute(req, path, get, body) {
  const versioned = get && directoryVersionRoute(req, path);
  if (versioned) return versioned;
  const dm = new RegExp(`^${R}/ehr/([^/]+)/directory$`).exec(path);
  if (!dm) return undefined;
  const ehr = dm[1];
  const d = directoryState(ehr);
  if (d === undefined) return [404, { error: "no such EHR" }];
  const none = [404, { error: "Not Found" }];
  const current = d && `${ehr}::mock.example.org::${d.n}`;
  const guard = req.headers["if-match"]?.replaceAll('"', "") ?? new URL(req.url, "http://x").searchParams.get("version_uid");
  if (get) return d ? [200, directoryBody(ehr, d)] : none;
  if (req.method === "POST") {
    if (d) return [409, { error: "directory already exists" }];
    { const f = JSON.parse(body); directories.set(ehr, { n: 1, folder: f, versions: [{ n: 1, folder: f, time: new Date().toISOString() }] }); }
    directories.delete(`${ehr}#deleted`);
    return [201, { __raw: "", type: "application/json" }];
  }
  if (!d) return none;
  if (guard !== current) return [412, { error: `version ${guard} does not match ${current}` }];
  if (req.method === "PUT") {
    { const f = JSON.parse(body); directories.set(ehr, { n: d.n + 1, folder: f, versions: [...d.versions, { n: d.n + 1, folder: f, time: new Date().toISOString() }] }); }
    return [200, { __raw: "", type: "application/json" }];
  }
  if (req.method !== "DELETE") return undefined;
  directories.delete(ehr);
  directories.set(`${ehr}#deleted`, true);
  return [204, { __raw: "", type: "application/json" }];
}

// Server-side STORED_QUERY definitions: GET /definition/query[/{name}[/{version}]] and POST /query/{name}[/{version}].
const STORED = [
  { name: "org.example::ehrs_by_subject", version: "1.0.0", type: "aql", saved_time: "2026-03-01T09:00:00Z", q: "SELECT e/ehr_id/value AS ehr_id, e/time_created/value AS created\nFROM EHR e\nWHERE e/ehr_status/subject/external_ref/id/value = $subject\nLIMIT $limit" },
  { name: "org.example::recent_ehrs", version: "2.1.0", type: "aql", saved_time: "2026-05-12T14:30:00Z", q: "SELECT e/ehr_id/value AS ehr_id, e/system_id/value AS system_id\nFROM EHR e\nLIMIT 5" },
];
function storedRoutes(req, path, body) {
  const dm = new RegExp(`^${R}/definition/query(?:/([^/]+)(?:/([^/]+))?)?$`).exec(path);
  if (dm && req.method === "GET") {
    if (!dm[1]) return [200, STORED.map(({ q, ...rest }) => rest)];
    const hit = STORED.find((s) => s.name === decodeURIComponent(dm[1]) && (!dm[2] || s.version === dm[2]));
    return hit ? [200, hit] : [404, { error: "no such stored query" }];
  }
  const qm = new RegExp(`^${R}/query/([^/]+)(?:/([^/]+))?$`).exec(path);
  if (!qm || qm[1] === "aql" || req.method !== "POST") return undefined;
  const hit = STORED.find((s) => s.name === decodeURIComponent(qm[1]) && (!qm[2] || s.version === qm[2]));
  if (!hit) return [404, { error: "no such stored query" }];
  const params = JSON.parse(body || "{}").query_parameters ?? {};
  const missing = [...hit.q.matchAll(/\$([a-z_]+)/g)].map((m) => m[1]).filter((n) => !(n in params));
  if (missing.length) return [400, { error: "Bad Request", message: `Missing query parameter(s): ${missing.join(", ")}` }];
  return aql(hit.q.replace(/\$limit/, params.limit ?? "50"));
}

function route(req, path, body) {
  const alt = altFormats(path);
  if (alt) return alt;
  if (path === "/rest/status") return [200, { ehrbase_version: "2.7.0", openehr_sdk_version: "2.19.0" }];
  if (path === `${R}/definition/template/adl1.4` && req.method === "GET") return [200, TEMPLATES.filter((t) => !goneTemplates.has(t.template_id))];
  const tpl = templateRoute(req, path);
  if (tpl) return tpl;
  const get = req.method === "GET";
  const dir = directoryRoute(req, path, get, body);
  if (dir) return dir;
  const cm = new RegExp(`^${R}/ehr/([^/]+)/composition/([^/]+)$`).exec(path);
  if (cm && get) return [200, /flat/.test(req.headers.accept || "") ? (flatStore.get(cm[2].split("::")[0]) ?? COMPOSITION_FLAT) : compositionJson(cm[2])];
  const written = writeRoutes(req, path, get, cm, body);
  if (written) return written;
  const stored = storedRoutes(req, path, body);
  if (stored) return stored;
  if (path === `${R}/query/aql` && req.method === "POST") return aql(JSON.parse(body).q);
  return [404, { error: "Not Found", path }];
}

// The AQL of a JSON request body, for the request log (bodies can be XML, e.g. OPT uploads).
function queryOf(body) {
  try {
    return body ? JSON.parse(body).q : undefined;
  } catch {
    return undefined;
  }
}

http.createServer((req, res) => {
  let body = "";
  req.on("data", (c) => (body += c));
  req.on("end", () => {
    const send = (code, obj) => {
      if (obj?.__raw !== undefined) { res.writeHead(code, { "content-type": obj.type, ...(obj.location ? { location: obj.location } : {}) }); return res.end(obj.__raw); }
      res.writeHead(code, { "content-type": "application/json" });
      res.end(JSON.stringify(obj));
    };
    const path = req.url.split("?")[0];
    if (path === "/api/v0/events") { // Aptabase ingest: record headers + body, no auth
      log({ aptabase: true, app_key: req.headers["app-key"], body: JSON.parse(body || "[]") });
      return send(200, {});
    }
    const ok = process.env.MOCK_NOAUTH || req.headers.authorization === AUTH;
    log({ method: req.method, path, auth_ok: ok, accept: req.headers.accept, q: queryOf(body) });
    if (!ok) return send(401, { error: "Unauthorized" });
    const [code, obj] = route(req, path, body);
    send(code, obj);
  });
}).listen(Number(port), "127.0.0.1", () => console.error(`mock CDR on :${port}`));
