import { describe, expect, it } from "vitest";
import { filterTxServers, sameUrl, type TxServer } from "./txServers";

const mk = (name: string, url: string, code: string, regName: string): TxServer => ({
  name,
  url,
  fhir_version: "R4",
  registry_code: code,
  registry_name: regName,
  access_info: null,
  requires_auth: false,
  authoritative: [],
});
const servers = [
  mk("tx.fhir.org", "http://tx.fhir.org/r4", "hl7", "HL7 Terminology Services"),
  mk("HL7 Switzerland Terminology Server", "https://tx.fhir.ch/r4", "hl7-ch", "HL7 Switzerland"),
  mk("HL7 Germany Terminology Server", "https://tx.fhir.de/fhir", "hl7-de", "HL7 Germany"),
];

describe("filterTxServers", () => {
  it("returns everything for an empty query", () => {
    expect(filterTxServers(servers, "  ")).toHaveLength(3);
  });
  it("finds the Swiss server by 'swiss' and 'ch'", () => {
    expect(filterTxServers(servers, "swiss").map((s) => s.url)).toEqual(["https://tx.fhir.ch/r4"]);
    expect(filterTxServers(servers, "ch").map((s) => s.url)).toContain("https://tx.fhir.ch/r4");
  });
  it("requires all terms to match", () => {
    expect(filterTxServers(servers, "hl7 germany")).toHaveLength(1);
    expect(filterTxServers(servers, "hl7 nowhere")).toHaveLength(0);
  });
});

describe("sameUrl", () => {
  it("ignores trailing slash and case", () => {
    expect(sameUrl("https://TX.fhir.ch/r4/", "https://tx.fhir.ch/r4")).toBe(true);
    expect(sameUrl("https://a", "https://b")).toBe(false);
  });
  it("keeps path, query and userinfo case significant", () => {
    expect(sameUrl("https://example.org/FHIR", "https://example.org/fhir")).toBe(false);
    expect(sameUrl("https://example.org?v=A", "https://example.org?v=a")).toBe(false);
    expect(sameUrl("https://User@example.org", "https://user@example.org")).toBe(false);
    expect(sameUrl("HTTPS://Example.ORG/FHIR/", "https://example.org/FHIR")).toBe(true);
  });
});
