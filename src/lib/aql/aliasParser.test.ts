import { describe, expect, it } from "vitest";
import { isArchetypeId, parseAliases } from "./aliasParser";

describe("parseAliases archetype IDs", () => {
  it("binds openEHR archetypes", () => {
    const [, obs] = parseAliases(
      "FROM EHR e CONTAINS OBSERVATION obs[openEHR-EHR-OBSERVATION.blood_pressure.v2]",
    );
    expect(obs).toEqual({
      alias: "obs",
      rmType: "OBSERVATION",
      archetypeId: "openEHR-EHR-OBSERVATION.blood_pressure.v2",
    });
  });

  it("binds archetypes from other originators", () => {
    const [binding] = parseAliases("CONTAINS OBSERVATION o[org.example-EHR-OBSERVATION.pulse.v1]");
    expect(binding?.archetypeId).toBe("org.example-EHR-OBSERVATION.pulse.v1");
  });

  it("keeps binding a half-typed archetype ID", () => {
    const [binding] = parseAliases("CONTAINS OBSERVATION o[openEHR-EHR-OBSERVATION.blood_pre]");
    expect(binding?.archetypeId).toBe("openEHR-EHR-OBSERVATION.blood_pre");
  });

  it("leaves archetypeId undefined for other predicates (known limitation: completion falls back to generic RM paths)", () => {
    const bindings = parseAliases(
      "FROM EHR e[ehr_id/value='x'] CONTAINS OBSERVATION obs[name/value='Blood Pressure']",
    );
    expect(bindings.map((b) => b.archetypeId)).toEqual([undefined, undefined]);
  });
});

describe("isArchetypeId", () => {
  it("accepts archetype IDs and rejects node codes", () => {
    expect(isArchetypeId("openEHR-EHR-COMPOSITION.encounter.v1")).toBe(true);
    expect(isArchetypeId("at0001")).toBe(false);
    expect(isArchetypeId("id5")).toBe(false);
    expect(isArchetypeId(undefined)).toBe(false);
  });
});
