import { describe, expect, it } from "vitest";
import {
  bucketDurationMs,
  bucketRowCount,
  classifyConnectionError,
  classifyCredentialBackend,
  createDedupeLimiter,
  isCredentialError,
  endpointCategory,
  errorStatusClass,
  majorMinor,
  upgradedFromVersion,
} from "./analyticsProps";

describe("classifyConnectionError", () => {
  it.each([
    ["Server returned HTTP 401", "auth"],
    ["Server returned HTTP 403", "auth"],
    ["Server returned HTTP 404", "not_found"],
    ["Server returned HTTP 503", "server_error"],
    ["invalid peer certificate: UnknownIssuer", "tls"],
    ["operation timed out", "timeout"],
    ["Request failed: error sending request for url (https://x.example/)", "network"],
    ["something unexpected", "other"],
  ])("%s -> %s", (message, expected) => {
    expect(classifyConnectionError(message)).toBe(expected);
  });

  it("never echoes the message", () => {
    expect(classifyConnectionError("secret-token-123")).toBe("other");
  });
});

describe("errorStatusClass", () => {
  it("classifies failures and HTTP errors only", () => {
    expect(errorStatusClass("failed", 0)).toBe("network");
    expect(errorStatusClass("complete", 404)).toBe("4xx");
    expect(errorStatusClass("complete", 500)).toBe("5xx");
    expect(errorStatusClass("complete", 200)).toBeNull();
    expect(errorStatusClass("pending", 0)).toBeNull();
  });
});

describe("buckets", () => {
  it("buckets row counts", () => {
    expect([0, 1, 10, 11, 100, 101].map(bucketRowCount)).toEqual([
      "0",
      "1-10",
      "1-10",
      "11-100",
      "11-100",
      "100+",
    ]);
  });

  it("buckets durations", () => {
    expect([5, 99, 100, 999, 1000, 4999, 5000].map(bucketDurationMs)).toEqual([
      "<100ms",
      "<100ms",
      "<1s",
      "<1s",
      "<5s",
      "<5s",
      "5s+",
    ]);
  });
});

describe("majorMinor", () => {
  it("keeps only major.minor", () => {
    expect(majorMinor("2.26.0-SNAPSHOT")).toBe("2.26");
    expect(majorMinor("v2.3.1")).toBe("2.3");
    expect(majorMinor("2.26")).toBe("2.26");
  });

  it("returns null for anything else", () => {
    expect(majorMinor(null)).toBeNull();
    expect(majorMinor("")).toBeNull();
    expect(majorMinor("2")).toBeNull();
    expect(majorMinor("abc.def")).toBeNull();
    expect(majorMinor("2.x")).toBeNull();
  });
});

describe("endpointCategory", () => {
  it.each([
    ["https://cdr.example/rest/openehr/v1/ehr/123/composition/abc", "composition"],
    ["https://cdr.example/rest/openehr/v1/ehr/123", "ehr"],
    ["https://cdr.example/rest/openehr/v1/query/aql?q=secret", "query"],
    ["https://cdr.example/rest/openehr/v1/definition/template/adl1.4", "template"],
    ["https://cdr.example/rest/openehr/v1/ehr/1/directory/x", "directory"],
    ["https://cdr.example/rest/openehr/v1/ehr/1/contribution/x", "contribution"],
    ["https://cdr.example/ehrbase/rest/admin/template/x", "admin"],
    ["https://cdr.example/rest/status", "other"],
  ])("%s -> %s", (url, expected) => {
    expect(endpointCategory(url)).toBe(expected);
  });
});

describe("upgradedFromVersion", () => {
  it("returns the previous version on an upgrade", () => {
    expect(upgradedFromVersion("0.10.2", null, "0.10.3")).toBe("0.10.2");
  });
  it("prefers last_launched_version over last_seen_version", () => {
    expect(upgradedFromVersion("0.10.2", "0.9.0", "0.10.3")).toBe("0.10.2");
  });
  it("falls back to last_seen_version for installs predating last_launched_version", () => {
    expect(upgradedFromVersion(null, "0.10.2", "0.10.3")).toBe("0.10.2");
  });
  it("is null on a fresh install", () => {
    expect(upgradedFromVersion(null, null, "0.10.3")).toBeNull();
  });
  it("is null on a same-version relaunch, even if last_seen_version is stale", () => {
    expect(upgradedFromVersion("0.10.3", "0.9.0", "0.10.3")).toBeNull();
  });
});

describe("classifyCredentialBackend", () => {
  it("maps known backends and everything else to unknown", () => {
    expect(classifyCredentialBackend("os_keychain")).toBe("os_keychain");
    expect(classifyCredentialBackend("encrypted_file")).toBe("encrypted_file");
    expect(classifyCredentialBackend("/home/alice/secret")).toBe("unknown");
    expect(classifyCredentialBackend(null)).toBe("unknown");
  });
});

describe("isCredentialError", () => {
  it.each([
    ["Keychain store error: denied", true],
    ["Keychain vault is corrupt: eof", true],
    ["Encryption key not loaded", true],
    ["Decryption error: bad tag", true],
    ["Server name is required", false],
  ])("%s -> %s", (message, expected) => {
    expect(isCredentialError(message)).toBe(expected);
    expect(isCredentialError(new Error(message))).toBe(expected);
  });

  it("is false for non-text values", () => {
    expect(isCredentialError(42)).toBe(false);
  });
});

describe("createDedupeLimiter", () => {
  it("accepts each key once and stops at the cap", () => {
    const allow = createDedupeLimiter(2);
    expect(allow("a")).toBe(true);
    expect(allow("a")).toBe(false);
    expect(allow("b")).toBe(true);
    expect(allow("c")).toBe(false);
  });
});
