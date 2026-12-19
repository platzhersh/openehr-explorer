// `openehr-explorer://` deep links (OEH-174). Everything in a link is untrusted
// input: it is parsed against a whitelist here, shown in a confirmation dialog,
// and only then applied. Never put a credential in a link: credential-like
// parameters are refused, at the top level and in a collection `url`'s query.
//
//   openehr-explorer://open-query?aql=…&title=…&template=…&src=badge
//   openehr-explorer://add-server?name=…&url=https://…&type=ehrbase&prefix=/rest/openehr/v1&src=…
//   openehr-explorer://add-sandbox?preset=ferroehr_public&src=docs
//   openehr-explorer://open-collection?url=https://github.com/org/repo&src=…

import { SANDBOX_PRESETS, type SandboxPresetId } from "./sandboxPresets";

export const DEEP_LINK_SCHEME = "openehr-explorer:";

export const MAX_AQL_LENGTH = 20_000;
export const MAX_NAME_LENGTH = 100;
export const MAX_COLLECTION_BYTES = 1_000_000;
export const MAX_COLLECTION_QUERIES = 200;

const SERVER_TYPES = ["ehrbase", "better_platform", "ferro_ehr", "generic"] as const;
export type DeepLinkServerType = (typeof SERVER_TYPES)[number];

export type DeepLinkAction =
  | { kind: "open-query"; aql: string; title: string; template: string | null; src: string | null }
  | {
      kind: "add-server";
      name: string;
      baseUrl: string;
      serverType: DeepLinkServerType;
      apiPathPrefix: string | null;
      src: string | null;
    }
  | { kind: "add-sandbox"; presetId: SandboxPresetId; src: string | null }
  | { kind: "open-collection"; url: string; src: string | null };

export type DeepLinkResult = { ok: true; action: DeepLinkAction } | { ok: false; error: string };

// Parameters that would smuggle secrets in; a link carrying one is refused
// rather than silently stripped, so a generator of such links notices.
// Names are normalised (lowercase, letters and digits only) before matching, so
// `access_token`, `API-Key` and `clientSecret` are caught as well as `token`.
const CREDENTIAL_EXACT = new Set(["user", "pass", "key", "auth", "sig", "jwt", "sas"]);
const CREDENTIAL_FRAGMENTS = [
  "username",
  "password",
  "passwd",
  "pwd",
  "token",
  "secret",
  "apikey",
  "authorization",
  "credential",
  "bearer",
  "sessionid",
  "signature",
  "privatekey",
  "accesskey",
];

function isCredentialParam(name: string): boolean {
  const n = name.toLowerCase().replace(/[^a-z0-9]/g, "");
  return CREDENTIAL_EXACT.has(n) || CREDENTIAL_FRAGMENTS.some((f) => n.includes(f));
}

const SRC_PATTERN = /^[a-z0-9][a-z0-9_-]{0,31}$/;
// A path prefix is plain URL path characters; no query, fragment or `..`.
const PREFIX_PATTERN = /^\/?[A-Za-z0-9._~\-/]*$/;
const TEMPLATE_PATTERN = /^[A-Za-z0-9._~ \-:()]{1,200}$/;

function fail(error: string): DeepLinkResult {
  return { ok: false, error };
}

function cleanText(value: string | null, max: number): string {
  // Control characters (other than the newlines/tabs AQL may contain) are dropped,
  // and so are invisible formatting characters that could disguise text in the
  // confirmation dialog: zero-width, bidi overrides/isolates, line/paragraph
  // separators and the BOM.
  return (
    (value ?? "")
      // eslint-disable-next-line no-control-regex
      .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, "")
      .replace(/[\u200b-\u200f\u2028-\u202e\u2060-\u2064\u2066-\u2069\ufeff]/g, "")
      .slice(0, max)
  );
}

/** An http(s) URL without embedded credentials, or `null`. */
export function safeHttpUrl(raw: string | null): URL | null {
  if (!raw) return null;
  let url: URL;
  try {
    url = new URL(raw.trim());
  } catch {
    return null;
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") return null;
  if (url.username || url.password) return null;
  return url;
}

/** Parse the `src` attribution tag; unknown shapes become `null`, never an error. */
function parseSrc(value: string | null): string | null {
  const v = value?.trim().toLowerCase() ?? "";
  return SRC_PATTERN.test(v) ? v : null;
}

type Params = URLSearchParams;
type Src = string | null;

/** Strip trailing slashes with a plain scan (a `/\/+$/` regex backtracks on long runs). */
export function trimTrailingSlashes(value: string): string {
  let end = value.length;
  while (end > 0 && value[end - 1] === "/") end--;
  return value.slice(0, end);
}

function parseOpenQuery(params: Params, src: Src): DeepLinkResult {
  const aql = cleanText(params.get("aql"), MAX_AQL_LENGTH + 1);
  if (!aql.trim()) return fail("The link contains no query.");
  if (aql.length > MAX_AQL_LENGTH) return fail("The query in the link is too long.");
  const template = params.get("template")?.trim() ?? "";
  return {
    ok: true,
    action: {
      kind: "open-query",
      aql,
      title: cleanText(params.get("title"), MAX_NAME_LENGTH).trim(),
      template: TEMPLATE_PATTERN.test(template) ? template : null,
      src,
    },
  };
}

function validPrefix(prefix: string | null): boolean {
  return prefix === null || (PREFIX_PATTERN.test(prefix) && !prefix.includes(".."));
}

function parseAddServer(params: Params, src: Src): DeepLinkResult {
  const url = safeHttpUrl(params.get("url"));
  if (!url) return fail("The server URL must be a plain http(s) URL without credentials.");
  if (url.search || url.hash) return fail("The server URL must not contain a query or fragment.");
  const serverType = (params.get("type") ?? "generic") as DeepLinkServerType;
  if (!SERVER_TYPES.includes(serverType)) return fail("Unknown server type.");
  const prefix = params.get("prefix");
  if (!validPrefix(prefix)) return fail("Invalid API path prefix.");
  const name = cleanText(params.get("name"), MAX_NAME_LENGTH).trim() || url.host;
  return {
    ok: true,
    action: {
      kind: "add-server",
      name,
      baseUrl: trimTrailingSlashes(`${url.origin}${url.pathname}`),
      serverType,
      apiPathPrefix: prefix,
      src,
    },
  };
}

// A preset is chosen by id only: the link carries no URL or credentials, so it
// can only ever point at a sandbox the app already knows.
function parseAddSandbox(params: Params, src: Src): DeepLinkResult {
  const preset = SANDBOX_PRESETS.find((p) => p.id === params.get("preset"));
  if (!preset) return fail("Unknown sandbox preset.");
  return { ok: true, action: { kind: "add-sandbox", presetId: preset.id, src } };
}

function parseOpenCollection(params: Params, src: Src): DeepLinkResult {
  const url = safeHttpUrl(params.get("url"));
  if (url?.protocol !== "https:") return fail("The collection URL must be https.");
  if ([...url.searchParams.keys()].some(isCredentialParam)) {
    return fail("Links must not contain credentials.");
  }
  return { ok: true, action: { kind: "open-collection", url: url.toString(), src } };
}

const PARSERS: Record<string, (params: Params, src: Src) => DeepLinkResult> = {
  "open-query": parseOpenQuery,
  "add-server": parseAddServer,
  "add-sandbox": parseAddSandbox,
  "open-collection": parseOpenCollection,
};

export function parseDeepLink(raw: string): DeepLinkResult {
  const input = raw.trim();
  if (input.length > MAX_AQL_LENGTH + 2_000) return fail("The link is too long.");
  if (!input.toLowerCase().startsWith(`${DEEP_LINK_SCHEME}//`)) {
    return fail("Not an openehr-explorer:// link.");
  }
  const rest = input.slice(DEEP_LINK_SCHEME.length + 2);
  const hashAt = rest.indexOf("#");
  const withoutHash = hashAt === -1 ? rest : rest.slice(0, hashAt);
  const queryAt = withoutHash.indexOf("?");
  const actionName = trimTrailingSlashes(
    queryAt === -1 ? withoutHash : withoutHash.slice(0, queryAt),
  ).toLowerCase();
  const params = new URLSearchParams(queryAt === -1 ? "" : withoutHash.slice(queryAt + 1));

  if ([...params.keys()].some((name) => isCredentialParam(name))) {
    return fail("Links must not contain credentials.");
  }
  const parser = Object.prototype.hasOwnProperty.call(PARSERS, actionName)
    ? PARSERS[actionName]
    : undefined;
  return parser ? parser(params, parseSrc(params.get("src"))) : fail("Unknown link action.");
}

/** Build a link; the inverse of `parseDeepLink`. */
export function buildDeepLink(action: string, params: Record<string, string | null | undefined>) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value) query.set(key, value);
  }
  return `${DEEP_LINK_SCHEME}//${action}?${query.toString()}`;
}

/**
 * Where to fetch a collection from. A GitHub repo URL maps to
 * `openehr-explorer.json` at the repo root, a `tree/<ref>/<folder>` URL to that
 * folder, a `blob/<ref>/<file>` URL to that file; any other https URL is fetched
 * as is. Returns `null` for hosts we won't read.
 */
function githubRawUrl(pathname: string): string | null {
  const [owner, repo, kind, ref, ...rest] = pathname.split("/").filter(Boolean);
  if (!owner || !repo) return null;
  const name = repo.replace(/\.git$/, "");
  // Branch names containing "/" are not supported.
  // Segments may be percent-encoded ("team%20queries"), but never as a slash or backslash.
  const SAFE_SEGMENT = /^(?:[\w.+@=-]|%(?!2[fF]|5[cC])[0-9A-Fa-f]{2})*$/;
  if (![owner, name, ref ?? "", ...rest].every((s) => SAFE_SEGMENT.test(s))) return null;
  const base = `https://raw.githubusercontent.com/${owner}/${name}`;
  // blob/<ref>/<path>: that file.
  if (kind === "blob" && ref && rest.length > 0) return `${base}/${ref}/${rest.join("/")}`;
  // tree/<ref>/<folder>: openehr-explorer.json in it; otherwise the repo root.
  const isTree = kind === "tree" && !!ref;
  const folder = isTree ? rest.join("/") : "";
  const prefix = folder ? `${folder}/` : "";
  return `${base}/${isTree ? ref : "HEAD"}/${prefix}openehr-explorer.json`;
}

export function resolveCollectionUrl(raw: string): string | null {
  const url = safeHttpUrl(raw);
  if (url?.protocol !== "https:") return null;
  return url.hostname === "github.com" ? githubRawUrl(url.pathname) : url.toString();
}

export interface CollectionQuery {
  name: string;
  query: string;
}
export interface Collection {
  name: string;
  queries: CollectionQuery[];
}

/** The `openehr-explorer.json` text for a set of queries; the inverse of `parseCollection`. */
export function serializeCollection(name: string, queries: CollectionQuery[]): string {
  const body: Collection = {
    name,
    queries: queries.map((q) => ({ name: q.name, query: q.query })),
  };
  return `${JSON.stringify(body, null, 2)}\n`;
}

/** One `{ name, query }` entry, cleaned like link text; `null` if it is invalid. */
function parseCollectionQuery(item: unknown): CollectionQuery | null {
  if (typeof item !== "object" || item === null) return null;
  const { name, query } = item as { name?: unknown; query?: unknown };
  if (typeof name !== "string" || typeof query !== "string") return null;
  // Same cleaning as `open-query`: the confirmation never shows a collection's
  // query text, so invisible and control characters must not survive into it.
  if (query.length > MAX_AQL_LENGTH * 2) return null;
  const cleanQuery = cleanText(query, MAX_AQL_LENGTH + 1);
  if (!cleanQuery.trim() || cleanQuery.length > MAX_AQL_LENGTH) return null;
  // Judge the name after cleaning: control characters and truncation can leave it empty.
  const cleanName = cleanText(name, MAX_NAME_LENGTH).trim();
  return cleanName ? { name: cleanName, query: cleanQuery } : null;
}

/** Validate a downloaded `openehr-explorer.json`: `{ name?, queries: [{ name, query }] }`. */
export function parseCollection(text: string): Collection | null {
  if (text.length > MAX_COLLECTION_BYTES) return null;
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    return null;
  }
  if (typeof data !== "object" || data === null) return null;
  const { name, queries } = data as { name?: unknown; queries?: unknown };
  if (!Array.isArray(queries) || queries.length === 0 || queries.length > MAX_COLLECTION_QUERIES) {
    return null;
  }
  const out: CollectionQuery[] = [];
  for (const item of queries) {
    const parsed = parseCollectionQuery(item);
    if (!parsed) return null;
    out.push(parsed);
  }
  return {
    name:
      typeof name === "string" && name.trim()
        ? cleanText(name, MAX_NAME_LENGTH).trim()
        : "Shared collection",
    queries: out,
  };
}
