// Preset server profiles for sandboxes (OEH-175), so someone without a CDR of
// their own can run a query in their first session.
//
// Presets never carry credentials, not even published demo ones: the user
// types them, and `credentialsHint` says where to find them.

import type { ServerProfileInput } from "../stores/server";
import type { SavedQuery } from "../stores/query";
import { customApiPrefixLabel } from "./apiPath";

export type SandboxPresetId =
  | "ehrbase_public"
  | "ferroehr_public"
  | "better"
  | "ehrbase_local"
  | "ferroehr_local";

export interface SandboxPreset {
  id: SandboxPresetId;
  name: string;
  description: string;
  server_type: ServerProfileInput["server_type"];
  base_url: string;
  auth: "none" | "basic" | "bearer";
  /** Where to get the credentials; empty when none are needed. */
  credentialsHint: string;
  helpUrl: string;
}

const DOCS = "https://openehr-explorer.dev/docs.html";

export const SANDBOX_PRESETS: SandboxPreset[] = [
  {
    id: "ehrbase_public",
    name: "EHRbase Sandbox",
    description: "Free public test server. Never store real patient data.",
    server_type: "ehrbase",
    base_url: "https://sandbox.ehrbase.org/ehrbase",
    auth: "basic",
    credentialsHint: "You need a free account: register on the sandbox portal, then enter it here.",
    helpUrl: "https://sandkiste.ehrbase.org/register",
  },
  {
    id: "ferroehr_public",
    name: "FerroEHR Sandbox",
    description: "Public demo server with synthetic data, wiped every night.",
    server_type: "ferro_ehr",
    base_url: "https://sandbox.ferroehr.eu/ferroehr",
    auth: "basic",
    credentialsHint: "No registration: everyone shares one demo account, ferroehr / ferroehr.",
    helpUrl: "https://sandbox.ferroehr.eu",
  },
  {
    id: "better",
    name: "Better Sandbox",
    description: "Hosted Better Platform. Needs your own account.",
    server_type: "better_platform",
    base_url: "https://cloud.better.care/ehr",
    auth: "bearer",
    credentialsHint: "Paste a bearer token from your own sandbox session (expires quickly).",
    helpUrl: `${DOCS}#better-sandbox-hosted`,
  },
  {
    id: "ehrbase_local",
    name: "EHRbase (local Docker)",
    description: "Your own EHRbase from this project's docker-compose.yml.",
    server_type: "ehrbase",
    base_url: "http://localhost:8080/ehrbase",
    auth: "basic",
    credentialsHint: "Use the credentials set in docker-compose.yml.",
    helpUrl: `${DOCS}#sandbox`,
  },
  {
    id: "ferroehr_local",
    name: "FerroEHR (local Docker)",
    description: "Your own FerroEHR from its release compose file.",
    server_type: "ferro_ehr",
    base_url: "http://localhost:8080/ferroehr",
    auth: "basic",
    credentialsHint: "Use the development user from the compose file.",
    helpUrl: `${DOCS}#ferroehr-local-docker`,
  },
];

export function presetProfile(preset: SandboxPreset, id: string): ServerProfileInput {
  const authByType: Record<SandboxPreset["auth"], ServerProfileInput["auth_method"]> = {
    basic: { type: "basic", username: "", password: "" },
    bearer: { type: "bearer", token: "" },
    none: { type: "none" },
  };
  const auth = authByType[preset.auth];
  return {
    id,
    name: preset.name,
    base_url: preset.base_url,
    server_type: preset.server_type,
    auth_method: auth,
    terminology_url: null,
    api_path_prefix: null,
  };
}

/**
 * Whether a saved profile already is this preset: same address, same server
 * type and the default API path. A profile at the same address with another
 * type or prefix (an `add-server` link can create one) talks to the server
 * differently, so it must not be reused for the preset.
 */
export function profileMatchesPreset(
  profile: { base_url: string; server_type: string; api_path_prefix?: string | null },
  preset: SandboxPreset,
): boolean {
  return (
    profile.base_url === preset.base_url &&
    profile.server_type === preset.server_type &&
    customApiPrefixLabel(profile.api_path_prefix) === null
  );
}

/** Portable AQL: runs on EHRbase, which rejects ORDER BY on EHR attributes. */
export const STARTER_QUERIES: { name: string; query: string }[] = [
  {
    name: "Starter: list EHRs",
    query: "SELECT e/ehr_id/value AS ehr_id, e/time_created/value AS created\nFROM EHR e\nLIMIT 20",
  },
  {
    name: "Starter: templates in use",
    query:
      "SELECT DISTINCT c/archetype_details/template_id/value AS template_id\nFROM EHR e CONTAINS COMPOSITION c\nLIMIT 50",
  },
  {
    name: "Starter: compositions",
    query:
      "SELECT c/uid/value AS uid, c/name/value AS name, c/context/start_time/value AS start_time\nFROM EHR e CONTAINS COMPOSITION c\nLIMIT 20",
  },
];

export function starterQueries(serverId: string, createdAt: string): SavedQuery[] {
  return STARTER_QUERIES.map(({ name, query }) => ({
    id: crypto.randomUUID(),
    name,
    query,
    server_id: serverId,
    created_at: createdAt,
  }));
}
