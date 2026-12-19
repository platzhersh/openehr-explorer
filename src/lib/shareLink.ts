// Shareable AQL query links (OEH-176): `https://openehr-explorer.dev/q#<payload>`.
//
// The payload lives in the URL fragment, so it never reaches a server, and it
// holds only the query text, an optional template id and an optional title —
// never server URLs, credentials or results. This file has no dependencies so
// the app and the static website page (website/src/pages/q.astro) share it.
//
// Format: `z.<base64url(deflate-raw(json))>`, or `p.<base64url(json)>` when the
// webview has no CompressionStream. Decoding accepts both.

export const SHARE_BASE_URL = "https://openehr-explorer.dev/q";
export const MAX_SHARED_AQL = 20_000;
// Largest JSON a valid payload can have: every UTF-16 unit of the query escaped
// as `\uXXXX` (6 bytes), plus room for the title, template id and keys.
export const MAX_SHARED_JSON_BYTES = MAX_SHARED_AQL * 6 + 3_000;
// Compressed input is fed in small chunks: some webviews inflate a whole input
// chunk before returning any of it, which would defeat the output limit.
const INPUT_CHUNK = 1024;
const MAX_FIELD = 200;

export interface SharedQuery {
  aql: string;
  title?: string;
  template?: string;
}

interface Wire {
  q: string;
  n?: string;
  t?: string;
}

function toBase64Url(bytes: Uint8Array): string {
  let binary = "";
  for (const byte of bytes) binary += String.fromCodePoint(byte);
  const b64 = btoa(binary).replace(/\+/g, "-").replace(/\//g, "_");
  let end = b64.length;
  while (end > 0 && b64[end - 1] === "=") end--;
  return b64.slice(0, end);
}

function fromBase64Url(text: string): Uint8Array {
  const padded = text.replace(/-/g, "+").replace(/_/g, "/");
  const binary = atob(padded.padEnd(Math.ceil(padded.length / 4) * 4, "="));
  return Uint8Array.from(binary, (c) => c.codePointAt(0) ?? 0);
}

/** Thrown when a query is too long to share (or a payload inflates past the limit). */
export class SharedQueryTooLargeError extends Error {
  constructor() {
    super("Query is too long to share.");
  }
}

// Reads incrementally and aborts as soon as the output passes `limit`, so a
// small, highly repetitive payload cannot inflate into a huge buffer.
async function pipe(
  bytes: Uint8Array,
  stream: CompressionStream | DecompressionStream,
  limit = Number.POSITIVE_INFINITY,
) {
  const writer = stream.writable.getWriter();
  let stopped = false;
  // One chunk at a time: each write waits for the reader, which is what keeps
  // the output limit effective. Written as a chain, not a loop, because the
  // writes are deliberately sequential.
  const writeFrom = async (at: number): Promise<void> => {
    if (stopped) return;
    if (at >= bytes.length) return writer.close();
    await writer.write(bytes.subarray(at, at + INPUT_CHUNK) as BufferSource);
    return writeFrom(at + INPUT_CHUNK);
  };
  const feed = writeFrom(0).catch(() => undefined);
  const reader = stream.readable.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.length;
    if (total > limit) {
      stopped = true;
      void reader.cancel().catch(() => undefined);
      void writer.abort().catch(() => undefined);
      throw new SharedQueryTooLargeError();
    }
    chunks.push(value);
  }
  await feed;
  const out = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.length;
  }
  return out;
}

export async function encodeSharedQuery(query: SharedQuery): Promise<string> {
  if (query.aql.length > MAX_SHARED_AQL) throw new SharedQueryTooLargeError();
  const wire: Wire = { q: query.aql };
  if (query.title) wire.n = query.title.slice(0, MAX_FIELD);
  if (query.template) wire.t = query.template.slice(0, MAX_FIELD);
  const json = new TextEncoder().encode(JSON.stringify(wire));
  if (json.length > MAX_SHARED_JSON_BYTES) throw new SharedQueryTooLargeError();
  if (typeof CompressionStream === "undefined") return `p.${toBase64Url(json)}`;
  return `z.${toBase64Url(await pipe(json, new CompressionStream("deflate-raw")))}`;
}

/** Decode a payload; `null` for anything malformed, oversized or of an unknown format. */
export async function decodeSharedQuery(payload: string): Promise<SharedQuery | null> {
  try {
    const dot = payload.indexOf(".");
    const kind = payload.slice(0, dot);
    const body = fromBase64Url(payload.slice(dot + 1));
    let bytes: Uint8Array;
    if (kind === "p") bytes = body;
    else if (kind === "z" && typeof DecompressionStream !== "undefined") {
      bytes = await pipe(body, new DecompressionStream("deflate-raw"), MAX_SHARED_JSON_BYTES);
    } else return null;
    if (bytes.length > MAX_SHARED_JSON_BYTES) return null;
    const wire = JSON.parse(new TextDecoder().decode(bytes)) as Partial<Wire>;
    if (typeof wire.q !== "string" || !wire.q.trim() || wire.q.length > MAX_SHARED_AQL) return null;
    const out: SharedQuery = { aql: wire.q };
    if (typeof wire.n === "string") out.title = wire.n.slice(0, MAX_FIELD);
    if (typeof wire.t === "string") out.template = wire.t.slice(0, MAX_FIELD);
    return out;
  } catch {
    return null;
  }
}

export async function buildShareUrl(query: SharedQuery): Promise<string> {
  return `${SHARE_BASE_URL}#${await encodeSharedQuery(query)}`;
}

/** The payload of a share URL (or bare fragment), without the leading `#`. */
export function payloadFromHash(hash: string): string {
  return hash.startsWith("#") ? hash.slice(1) : hash;
}

// The app rejects deep links longer than MAX_AQL_LENGTH + 2 000 characters
// (src/lib/deepLink.ts); a longer query can only be copied or shared by link.
export const MAX_DEEP_LINK_LENGTH = 22_000;

/**
 * `openehr-explorer://open-query?…` for a query, or `null` when the link would
 * be too long for the app to accept. `src` is the attribution tag (OEH-178).
 */
export function buildOpenQueryLink(query: SharedQuery, src: string): string | null {
  const params = new URLSearchParams({ aql: query.aql, src });
  if (query.title) params.set("title", query.title);
  if (query.template) params.set("template", query.template);
  const link = `openehr-explorer://open-query?${params.toString()}`;
  return link.length > MAX_DEEP_LINK_LENGTH ? null : link;
}
