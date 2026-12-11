import { describe, expect, it } from "vitest";
import {
  presetProfile,
  profileMatchesPreset,
  SANDBOX_PRESETS,
  starterQueries,
} from "./sandboxPresets";

describe("sandbox presets", () => {
  it("never ships credentials", () => {
    for (const preset of SANDBOX_PRESETS) {
      const auth = presetProfile(preset, "id").auth_method;
      if (auth.type === "basic") expect([auth.username, auth.password]).toEqual(["", ""]);
      if (auth.type === "bearer") expect(auth.token).toBe("");
    }
  });

  it("says where to get credentials whenever a preset needs them", () => {
    for (const preset of SANDBOX_PRESETS) {
      expect(preset.credentialsHint !== "").toBe(preset.auth !== "none");
    }
  });

  it("only uses http for local sandboxes", () => {
    for (const { base_url } of SANDBOX_PRESETS) {
      const url = new URL(base_url);
      if (url.protocol === "http:") expect(url.hostname).toBe("localhost");
    }
  });

  it("ties the starter queries to the new profile", () => {
    const queries = starterQueries("server-1", "2026-01-01T00:00:00Z");
    expect(queries).toHaveLength(3);
    expect(queries.every((q) => q.server_id === "server-1")).toBe(true);
    expect(new Set(queries.map((q) => q.id)).size).toBe(3);
  });
});

describe("profileMatchesPreset", () => {
  const ferro = SANDBOX_PRESETS.find((p) => p.id === "ferroehr_public")!;
  const base = { base_url: ferro.base_url, server_type: ferro.server_type };

  it("matches a profile built from the preset", () => {
    expect(profileMatchesPreset(presetProfile(ferro, "id"), ferro)).toBe(true);
  });

  it("treats the default prefix, spelled out, as compatible", () => {
    expect(profileMatchesPreset({ ...base, api_path_prefix: "/rest/openehr/v1/" }, ferro)).toBe(
      true,
    );
  });

  it("rejects a different server type at the same address", () => {
    expect(profileMatchesPreset({ ...base, server_type: "generic" }, ferro)).toBe(false);
  });

  it("rejects a custom or empty API prefix", () => {
    expect(profileMatchesPreset({ ...base, api_path_prefix: "/custom" }, ferro)).toBe(false);
    expect(profileMatchesPreset({ ...base, api_path_prefix: "" }, ferro)).toBe(false);
  });

  it("rejects a different address", () => {
    expect(profileMatchesPreset({ ...base, base_url: "https://other.example" }, ferro)).toBe(false);
  });
});
