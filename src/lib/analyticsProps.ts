/**
 * Pure helpers that turn raw values into the coarse, enum-like analytics props
 * allowed by ADR-0018. Nothing here may ever return free text, URLs, IDs or
 * error messages — every function maps its input onto a small fixed set.
 */

export type ConnectionFailureReason =
  | "auth"
  | "not_found"
  | "tls"
  | "timeout"
  | "network"
  | "server_error"
  | "other";

/** Classify a connection-test failure message into a fixed reason. */
export function classifyConnectionError(message: unknown): ConnectionFailureReason {
  // Only strings and Errors carry text we can classify; anything else is "other".
  let text = "";
  if (typeof message === "string") text = message;
  else if (message instanceof Error) text = message.message;
  const m = text.toLowerCase();
  if (m.includes("http 401") || m.includes("http 403") || m.includes("unauthorized")) {
    return "auth";
  }
  if (m.includes("http 404")) return "not_found";
  if (/http 5\d\d/.test(m)) return "server_error";
  if (m.includes("certificate") || m.includes("tls") || m.includes("ssl")) return "tls";
  if (m.includes("timed out") || m.includes("timeout")) return "timeout";
  if (
    m.includes("error sending request") ||
    m.includes("connect") ||
    m.includes("dns") ||
    m.includes("network")
  ) {
    return "network";
  }
  return "other";
}

export type StatusClass = "4xx" | "5xx" | "network";

/** Map a request-log entry onto a status class, or null when it is not an error. */
export function errorStatusClass(state: string, status: number): StatusClass | null {
  if (state === "failed") return "network";
  if (state !== "complete") return null;
  if (status >= 500) return "5xx";
  if (status >= 400) return "4xx";
  return null;
}

/** Bucket a row count so exact result sizes are never sent. */
export function bucketRowCount(n: number): "0" | "1-10" | "11-100" | "100+" {
  if (n <= 0) return "0";
  if (n <= 10) return "1-10";
  if (n <= 100) return "11-100";
  return "100+";
}

/** Bucket a duration in milliseconds. */
export function bucketDurationMs(ms: number): "<100ms" | "<1s" | "<5s" | "5s+" {
  if (ms < 100) return "<100ms";
  if (ms < 1000) return "<1s";
  if (ms < 5000) return "<5s";
  return "5s+";
}

/**
 * Reduce a version string to `major.minor` (e.g. "2.26.0-SNAPSHOT" → "2.26").
 * Returns null when it does not start with two numeric components.
 */
export function majorMinor(version: string | null | undefined): string | null {
  if (!version) return null;
  let i = version.toLowerCase().startsWith("v") ? 1 : 0;
  const readNumber = (): string => {
    const start = i;
    while (i < version.length && version[i] >= "0" && version[i] <= "9") i++;
    return version.slice(start, i);
  };
  const major = readNumber();
  if (!major || version[i] !== ".") return null;
  i++;
  const minor = readNumber();
  if (!minor) return null;
  return `${major}.${minor}`;
}

export type EndpointCategory =
  | "ehr"
  | "composition"
  | "directory"
  | "contribution"
  | "query"
  | "template"
  | "admin"
  | "other";

/**
 * Coarse category of the openEHR resource a URL addresses. Looks only at path
 * segments, so no IDs, hosts or query strings can leak through.
 */
export function endpointCategory(url: string): EndpointCategory {
  let path = url;
  const scheme = path.indexOf("://");
  if (scheme !== -1) {
    const slash = path.indexOf("/", scheme + 3);
    path = slash === -1 ? "" : path.slice(slash);
  }
  const cut = path.search(/[?#]/);
  if (cut !== -1) path = path.slice(0, cut);
  const segments = new Set(
    path
      .toLowerCase()
      .split("/")
      .filter((s) => s.length > 0),
  );

  if (segments.has("admin")) return "admin";
  if (segments.has("query")) return "query";
  if (segments.has("definition")) return "template";
  if (segments.has("composition") || segments.has("versioned_composition")) {
    return "composition";
  }
  if (segments.has("directory")) return "directory";
  if (segments.has("contribution")) return "contribution";
  if (segments.has("ehr") || segments.has("ehr_status")) return "ehr";
  return "other";
}

/** Map the update store's status onto the fixed `result` enum. */
export function updateCheckResult(
  status: string,
): "available" | "up_to_date" | "error" | "unknown" {
  if (status === "available") return "available";
  if (status === "up-to-date") return "up_to_date";
  if (status === "error") return "error";
  return "unknown";
}

/**
 * Decide whether this launch is the first one after an upgrade. Returns the
 * previous version, or null on a fresh install (no previous version known) or
 * a same-version relaunch. `lastLaunched` wins; `lastSeen` is the fallback for
 * installs that predate the `last_launched_version` setting.
 */
export function upgradedFromVersion(
  lastLaunched: string | null | undefined,
  lastSeen: string | null | undefined,
  current: string,
): string | null {
  const previous = lastLaunched ?? lastSeen ?? null;
  if (previous === null || previous === current) return null;
  return previous;
}

export type CredentialBackend = "os_keychain" | "encrypted_file" | "unknown";

/** Map the backend name reported by the Rust side onto a fixed enum. */
export function classifyCredentialBackend(value: unknown): CredentialBackend {
  return value === "os_keychain" || value === "encrypted_file" ? value : "unknown";
}

/**
 * True when a backend error comes from credential storage (keychain, vault or
 * the encrypted-file fallback). Used only to decide whether to report; the
 * message itself is never sent.
 */
export function isCredentialError(message: unknown): boolean {
  let text = "";
  if (typeof message === "string") text = message;
  else if (message instanceof Error) text = message.message;
  return /keychain|vault|encryption|decryption|cipher/i.test(text);
}

/**
 * Create a predicate that accepts each distinct key once, up to `max` keys.
 * Keeps failure events from exhausting the Aptabase quota.
 */
export function createDedupeLimiter(max: number): (key: string) => boolean {
  const seen = new Set<string>();
  return (key) => {
    if (seen.has(key) || seen.size >= max) return false;
    seen.add(key);
    return true;
  };
}
