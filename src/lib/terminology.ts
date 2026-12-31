import { invoke } from "@tauri-apps/api/core";

/**
 * Terminology systems recognised by name (rather than raw canonical URL) on
 * the Rust side — see `terminology_to_fhir_system` in `terminology.rs`. Any
 * other string is passed straight through as a canonical system URI, so this
 * list is a set of friendly shortcuts, not a restriction: it drives the
 * "common systems" dropdown in the Terminology Browser, whose picker always
 * lets you fall back to typing a raw URL for anything not listed here.
 */
export interface TerminologySystemOption {
  /** The identifier sent to the backend — matches a case in `terminology_to_fhir_system`. */
  value: string;
  /** Human-readable name shown in the dropdown. */
  label: string;
  /** The canonical FHIR CodeSystem URI this shortcut resolves to, shown as a hint. */
  uri: string;
}

// These `uri` values are canonical FHIR CodeSystem identifiers, not endpoints
// this app fetches — the spec mandates the exact `http://` string (e.g.
// `http://loinc.org` is LOINC's canonical URI everywhere in FHIR, unrelated
// to whether the terminology server itself is reached over TLS). Rewriting
// them to `https://` would silently break `$lookup`/`$validate-code` calls
// against any server that matches system URIs literally.
export const TERMINOLOGY_SYSTEMS: TerminologySystemOption[] = [
  { value: "SNOMED-CT", label: "SNOMED CT", uri: "http://snomed.info/sct" }, // NOSONAR
  { value: "LOINC", label: "LOINC", uri: "http://loinc.org" }, // NOSONAR
  { value: "ICD-10", label: "ICD-10", uri: "http://hl7.org/fhir/sid/icd-10" }, // NOSONAR
  { value: "ICD-11", label: "ICD-11", uri: "http://id.who.int/icd/release/11/mms" }, // NOSONAR
  { value: "ATC", label: "ATC (WHO)", uri: "http://www.whocc.no/atc" }, // NOSONAR
];

/**
 * Collapse a user-entered system identifier to a fixed, analytics-safe key
 * (ADR-0018: props must come from a known enum). Recognised shortcuts and
 * their canonical URIs map to the shortcut's lowercased value (e.g.
 * `"snomed-ct"`); anything else — including custom URLs, which could
 * identify an organisation's private code system — becomes `"other"`.
 */
export function terminologySystemAnalyticsKey(system: string): string {
  const needle = system.trim().toLowerCase();
  const match = TERMINOLOGY_SYSTEMS.find(
    (s) => s.value.toLowerCase() === needle || s.uri.toLowerCase() === needle,
  );
  return match ? match.value.toLowerCase() : "other";
}

/** The outcome of a passive lookup: a display term, or why there is none. */
export interface CodeLookup {
  display: string | null;
  /** Set when the terminology server was asked and the lookup failed; `null` otherwise. */
  error: string | null;
}

/**
 * Look up a terminology code's display name via the configured FHIR terminology server.
 * Never rejects: a lookup that fails comes back as `{ display: null, error }` so the
 * caller can say why the term did not resolve. With no terminology server configured
 * there is nothing to ask, so it resolves to `{ display: null, error: null }`.
 *
 * Used for passive/lazy resolution (composition/template tree hover). For
 * user-triggered lookups, use `describeCode` instead, which rejects so the caller
 * shows the error itself.
 */
export async function lookupCodeWithStatus(
  serverId: string,
  system: string,
  code: string,
): Promise<CodeLookup> {
  try {
    const display = await invoke<string | null>("lookup_code", { serverId, system, code });
    return { display, error: null };
  } catch (e) {
    return { display: null, error: String(e) };
  }
}

/**
 * Like `lookupCodeWithStatus`, but only the display term: failures are swallowed and
 * resolve to `null`, for callers that have nowhere to show a reason.
 */
export async function lookupCode(
  serverId: string,
  system: string,
  code: string,
): Promise<string | null> {
  return (await lookupCodeWithStatus(serverId, system, code)).display;
}

export interface TerminologyProperty {
  code: string;
  value: string;
}

/** `$lookup` properties whose value is always another concept's code, whatever the system. */
const CODE_VALUED_PROPERTIES = new Set(["parent", "child", "subsumedBy", "subsumes"]);

/**
 * Whether a `$lookup` property value can be followed with another `$lookup`.
 * The backend flattens values to strings, so a code is recognised by property
 * name (parent/child/...) or by being purely numeric (SNOMED CT attribute
 * values); booleans and free text such as `normalForm` stay plain text.
 */
export function isLookupableProperty(prop: TerminologyProperty): boolean {
  const value = prop.value.trim();
  if (!value || /\s/.test(value)) return false;
  return CODE_VALUED_PROPERTIES.has(prop.code) || /^\d+$/.test(value);
}

export interface CodeDescription {
  system: string;
  code: string;
  display: string | null;
  designations: string[];
  properties: TerminologyProperty[];
}

/**
 * Describe a single code via `CodeSystem/$lookup` — preferred term plus any
 * designations (synonyms/translations) and properties (e.g. `parent`,
 * `inactive`) the terminology server reports. Unlike `lookupCode`, this is a
 * user-triggered "run this query" action, so it rejects on failure (no
 * terminology server configured, network error, 404, …) rather than
 * resolving to `null` — the caller is expected to show the error.
 */
export function describeCode(
  serverId: string,
  system: string,
  code: string,
): Promise<CodeDescription> {
  return invoke<CodeDescription>("describe_code", { serverId, system, code });
}

export interface TerminologyConcept {
  system: string | null;
  code: string | null;
  display: string | null;
}

export interface ValueSetExpansion {
  total: number | null;
  concepts: TerminologyConcept[];
}

/**
 * Expand a value set via `ValueSet/$expand`. `valueSet` is a canonical URL
 * (or FHIR ValueSet id); `filter` narrows by display text for large value
 * sets; `count` caps how many concepts come back.
 */
export function expandValueSet(
  serverId: string,
  valueSet: string,
  filter?: string,
  count?: number,
): Promise<ValueSetExpansion> {
  return invoke<ValueSetExpansion>("expand_valueset", {
    serverId,
    valueSet,
    filter: filter || null,
    count: count ?? null,
  });
}

export interface CodeValidation {
  result: boolean;
  message: string | null;
  display: string | null;
}

/**
 * Test whether a code is a member of a value set (`ValueSet/$validate-code`
 * when `valueSet` is given) or simply valid in a code system
 * (`CodeSystem/$validate-code` otherwise).
 */
export function validateCode(
  serverId: string,
  system: string,
  code: string,
  valueSet?: string,
): Promise<CodeValidation> {
  return invoke<CodeValidation>("validate_code", {
    serverId,
    system,
    code,
    valueSet: valueSet || null,
  });
}

export interface SubsumptionResult {
  outcome: string;
}

/**
 * Test the subsumption relationship between two codes in the same code
 * system via `CodeSystem/$subsumes` — one of `equivalent`, `subsumes`,
 * `subsumed-by`, or `not-subsumed`.
 */
export function testSubsumption(
  serverId: string,
  system: string,
  codeA: string,
  codeB: string,
): Promise<SubsumptionResult> {
  return invoke<SubsumptionResult>("test_subsumption", {
    serverId,
    system,
    codeA,
    codeB,
  });
}
