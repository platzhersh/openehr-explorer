/**
 * An archetype ID: `originator-RM_NAME-RM_ENTITY.concept.vN`. The originator is
 * not fixed to `openEHR` (e.g. `org.example-EHR-OBSERVATION.x.v1`). Lenient on
 * the tail so a half-typed ID still binds while the user is completing it.
 * Template node IDs such as `at0001` or `id5` have no `-` and never match.
 */
const ARCHETYPE_ID_SOURCE = String.raw`[A-Za-z][\w.]*-[A-Za-z][\w]*-[A-Z][A-Z_]*\.[\w.-]+`;
const ARCHETYPE_ID_EXACT = new RegExp(`^${ARCHETYPE_ID_SOURCE}$`);

export function isArchetypeId(value: string | undefined): value is string {
  return value !== undefined && ARCHETYPE_ID_EXACT.test(value);
}

export interface AliasBinding {
  alias: string;
  rmType: string;
  /**
   * Set only when the `[...]` predicate contains an archetype ID. A predicate
   * of any other kind (`obs[name/value='Blood Pressure']`, `e[ehr_id/value=...]`)
   * leaves it undefined, and completion then uses the generic RM-shape paths
   * (tier 2) instead of the template's, with no indication to the user. Known,
   * intentional limitation: nothing else in a predicate identifies an archetype.
   */
  archetypeId?: string;
}

/**
 * Parse AQL query text to extract alias-to-RM-type bindings.
 *
 * Handles patterns like:
 *   FROM EHR e
 *   FROM EHR e[ehr_id/value='...']
 *   CONTAINS COMPOSITION c
 *   CONTAINS COMPOSITION c[openEHR-EHR-COMPOSITION.encounter.v1]
 *   CONTAINS OBSERVATION obs[openEHR-EHR-OBSERVATION.blood_pressure.v2]
 */
export function parseAliases(queryText: string): AliasBinding[] {
  const bindings: AliasBinding[] = [];
  const seen = new Set<string>();

  // Match: RM_TYPE alias or RM_TYPE alias[archetype_id_or_filter]
  // The RM type must be a known openEHR type keyword
  const rmTypes =
    "EHR|COMPOSITION|OBSERVATION|EVALUATION|INSTRUCTION|ACTION|ADMIN_ENTRY|CLUSTER|ELEMENT|SECTION";

  const pattern = new RegExp(`\\b(${rmTypes})\\s+([a-zA-Z_]\\w*)(?:\\s*\\[([^\\]]+)\\])?`, "gi");

  let match: RegExpExecArray | null;
  while ((match = pattern.exec(queryText)) !== null) {
    const rmType = match[1].toUpperCase();
    const alias = match[2];
    const bracketContent = match[3];

    // Skip if the "alias" is actually another RM type keyword (e.g., "CONTAINS COMPOSITION")
    if (new RegExp(`^(${rmTypes})$`, "i").test(alias)) {
      continue;
    }

    // Skip duplicates (first wins)
    if (seen.has(alias.toLowerCase())) {
      continue;
    }
    seen.add(alias.toLowerCase());

    let archetypeId: string | undefined;
    if (bracketContent) {
      const archetypeMatch = bracketContent.match(new RegExp(ARCHETYPE_ID_SOURCE));
      if (archetypeMatch) {
        archetypeId = archetypeMatch[0];
      }
    }

    bindings.push({ alias, rmType, archetypeId });
  }

  return bindings;
}

/**
 * Find the alias binding for a given alias name (case-insensitive).
 */
export function findAlias(bindings: AliasBinding[], alias: string): AliasBinding | undefined {
  return bindings.find((b) => b.alias.toLowerCase() === alias.toLowerCase());
}
