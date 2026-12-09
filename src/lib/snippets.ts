// "Copy as code" generators for the Request Inspector (OEH-177).
//
// The inspector log never holds secrets: the backend keeps only the auth
// scheme ("Basic [REDACTED]"). Every generator turns that into a placeholder
// read from an environment variable, so a snippet is safe to paste anywhere
// and runs once CDR_USER / CDR_PASSWORD or CDR_TOKEN are set.

export type SnippetLanguage = "curl" | "oehrpy" | "requests" | "fetch";

export const SNIPPET_LANGUAGES: { id: SnippetLanguage; label: string }[] = [
  { id: "curl", label: "curl" },
  { id: "oehrpy", label: "Python (oehrpy)" },
  { id: "requests", label: "Python (requests)" },
  { id: "fetch", label: "JavaScript (fetch)" },
];

export interface SnippetRequest {
  method: string;
  url: string;
  request_headers: Record<string, string>;
  request_body: string | null;
}

export interface SnippetOptions {
  /** Start the snippet with a comment line naming openEHR Explorer. */
  attribution: boolean;
}

const ATTRIBUTION = "generated with openEHR Explorer – openehr-explorer.dev";
const OPENEHR_ROOT = "/rest/openehr/v1";
/** Indentation of statements inside the oehrpy snippet's `async with` block. */
const BODY_INDENT = "        ";
/** Set by the HTTP library itself; repeating them breaks or clutters. */
const SKIPPED_HEADERS = new Set(["content-length", "host"]);

type Auth = "none" | "basic" | "bearer";

interface Normalised {
  method: string;
  url: string;
  headers: [string, string][];
  auth: Auth;
  cookie: boolean;
  body: string | null;
}

function normalise(request: SnippetRequest): Normalised {
  let auth: Auth = "none";
  let cookie = false;
  const headers: [string, string][] = [];
  for (const [key, value] of Object.entries(request.request_headers)) {
    const name = key.toLowerCase();
    if (name === "authorization") {
      auth = value.toLowerCase().startsWith("basic") ? "basic" : "bearer";
    } else if (name === "cookie") {
      cookie = true;
    } else if (!SKIPPED_HEADERS.has(name)) {
      headers.push([key, value]);
    }
  }
  return {
    method: request.method.toUpperCase(),
    url: request.url,
    headers,
    auth,
    cookie,
    body: request.request_body || null,
  };
}

function parseJson(body: string | null): unknown {
  if (body === null) return undefined;
  try {
    return JSON.parse(body);
  } catch {
    return undefined;
  }
}

function shellQuote(value: string): string {
  return `'${value.replace(/'/g, "'\\''")}'`;
}

function curl(r: Normalised): string {
  const parts = [`curl -X ${r.method}`, shellQuote(r.url)];
  // Double quotes so the shell expands the environment variables.
  if (r.auth === "basic") parts.push(`-u "$CDR_USER:$CDR_PASSWORD"`);
  if (r.auth === "bearer") parts.push(`-H "Authorization: Bearer $CDR_TOKEN"`);
  if (r.cookie) parts.push(`-H "Cookie: $CDR_COOKIE"`);
  for (const [key, value] of r.headers) parts.push(`-H ${shellQuote(`${key}: ${value}`)}`);
  // --data-binary keeps newlines; -d would strip them (breaks OPT XML).
  if (r.body !== null) parts.push(`--data-binary ${shellQuote(r.body)}`);
  return parts.join(" \\\n  ");
}

/** A JSON string literal is also a valid Python and JavaScript string. */
const quote = (value: string) => JSON.stringify(value);

/** Render a parsed JSON value as a Python literal. */
function pythonLiteral(value: unknown, indent = ""): string {
  if (value === null) return "None";
  if (typeof value === "boolean") return value ? "True" : "False";
  if (typeof value !== "object") return JSON.stringify(value);
  const inner = `${indent}    `;
  if (Array.isArray(value)) {
    if (value.length === 0) return "[]";
    const items = value.map((v) => `${inner}${pythonLiteral(v, inner)},`);
    return `[\n${items.join("\n")}\n${indent}]`;
  }
  const entries = Object.entries(value);
  if (entries.length === 0) return "{}";
  const items = entries.map(([k, v]) => `${inner}${quote(k)}: ${pythonLiteral(v, inner)},`);
  return `{\n${items.join("\n")}\n${indent}}`;
}

function pythonDict(entries: [string, string][], indent = ""): string {
  if (entries.length === 0) return "{}";
  const items = entries.map(([k, v]) => `${indent}    ${quote(k)}: ${v},`);
  return `{\n${items.join("\n")}\n${indent}}`;
}

function pythonHeaders(r: Normalised, indent = ""): string {
  const entries: [string, string][] = r.headers.map(([k, v]) => [k, quote(v)]);
  if (r.auth === "bearer") entries.push(["Authorization", `f"Bearer {os.environ['CDR_TOKEN']}"`]);
  if (r.cookie) entries.push(["Cookie", `os.environ["CDR_COOKIE"]`]);
  return pythonDict(entries, indent);
}

function requests(r: Normalised): string {
  const usesEnv = r.auth !== "none" || r.cookie;
  const lines = [usesEnv ? "import os\n\nimport requests\n" : "import requests\n"];
  const args = [quote(r.method), quote(r.url)];

  if (r.headers.length > 0 || r.auth === "bearer" || r.cookie) {
    lines.push(`headers = ${pythonHeaders(r)}`);
    args.push("headers=headers");
  }
  if (r.auth === "basic") args.push(`auth=(os.environ["CDR_USER"], os.environ["CDR_PASSWORD"])`);

  const json = parseJson(r.body);
  if (json !== undefined) {
    lines.push(`payload = ${pythonLiteral(json)}`);
    args.push("json=payload");
  } else if (r.body !== null) {
    lines.push(`payload = ${quote(r.body)}`);
    args.push(`data=payload.encode("utf-8")`);
  }

  args.push("timeout=30");
  lines.push(`\nresponse = requests.request(\n${args.map((a) => `    ${a},`).join("\n")}\n)`);
  lines.push("response.raise_for_status()");
  lines.push("print(response.text)");
  return lines.join("\n");
}

/**
 * The typed oehrpy call matching a request, or null when there is none.
 * oehrpy always calls `<base_url>/rest/openehr/v1/...`, so this only applies
 * to that layout.
 */
function oehrpyCall(r: Normalised, path: string, params: URLSearchParams): string[] | null {
  const json = parseJson(r.body) as Record<string, unknown> | undefined;

  if (r.method === "POST" && path === "/query/aql" && [...params].length === 0) {
    const { q, query_parameters, ...rest } = json ?? {};
    if (typeof q !== "string" || Object.keys(rest).length > 0) return null;
    const aql = q.includes('"""') || q.endsWith('"') || q.includes("\\") ? quote(q) : `"""${q}"""`;
    const args = ["aql"];
    const params = query_parameters
      ? [`query_parameters = ${pythonLiteral(query_parameters, BODY_INDENT)}`]
      : [];
    if (query_parameters) args.push("query_parameters=query_parameters");
    return [
      `aql = ${aql}`,
      ...params,
      `result = await client.query(${args.join(", ")})`,
      "print(result.as_dicts())",
    ];
  }

  const ehr = path.match(/^\/ehr\/([^/]+)$/);
  if (r.method === "GET" && ehr && [...params].length === 0) {
    return [`ehr = await client.get_ehr(${quote(decodeURIComponent(ehr[1]))})`, "print(ehr)"];
  }

  const composition = path.match(/^\/ehr\/([^/]+)\/composition\/([^/]+)$/);
  const format = params.get("format");
  if (r.method === "GET" && composition && format === "FLAT" && [...params].length === 1) {
    return [
      "composition = await client.get_composition(",
      `    ${quote(decodeURIComponent(composition[1]))},`,
      `    ${quote(decodeURIComponent(composition[2]))},`,
      "    format=CompositionFormat.FLAT,",
      ")",
      "print(composition.composition)",
    ];
  }

  const create = path.match(/^\/ehr\/([^/]+)\/composition$/);
  const templateId = params.get("templateId");
  if (r.method === "POST" && create && format === "FLAT" && templateId && json) {
    return [
      `flat = ${pythonLiteral(json, BODY_INDENT)}`,
      "created = await client.create_composition(",
      `    ${quote(decodeURIComponent(create[1]))},`,
      "    flat,",
      `    template_id=${quote(templateId)},`,
      "    format=CompositionFormat.FLAT,",
      ")",
      "print(created.uid)",
    ];
  }
  return null;
}

function isLoopback(hostname: string): boolean {
  return ["localhost", "127.0.0.1", "[::1]"].includes(hostname);
}

function oehrpy(r: Normalised): string {
  const url = new URL(r.url);
  const rootAt = url.pathname.indexOf(OPENEHR_ROOT);
  const baseUrl = rootAt === -1 ? url.origin : `${url.origin}${url.pathname.slice(0, rootAt)}`;
  const typed =
    rootAt === -1
      ? null
      : oehrpyCall(r, url.pathname.slice(rootAt + OPENEHR_ROOT.length), url.searchParams);

  const config = [quote(baseUrl)];
  if (r.auth === "basic") {
    config.push(`username=os.environ["CDR_USER"]`, `password=os.environ["CDR_PASSWORD"]`);
  }
  if (r.auth === "bearer") config.push(`auth_method=BearerAuth(os.environ["CDR_TOKEN"])`);
  // oehrpy refuses to send a token over plain http to a remote host.
  if (r.auth === "bearer" && url.protocol === "http:" && !isLoopback(url.hostname)) {
    config.push("allow_insecure_http=True");
  }

  let body: string[];
  if (typed) {
    body = typed;
  } else {
    // No typed method: use the client's authenticated httpx session.
    const headers: [string, string][] = r.headers.map(([k, v]) => [k, quote(v)]);
    if (r.cookie) headers.push(["Cookie", `os.environ["CDR_COOKIE"]`]);
    const args = [quote(r.method), quote(r.url.slice(baseUrl.length))];
    if (headers.length > 0) args.push(`headers=${pythonDict(headers, "    ")}`);
    if (r.body !== null) args.push(`content=${quote(r.body)}.encode("utf-8")`);
    body = [
      "response = await client.client.request(",
      ...args.map((a) => `    ${a},`),
      ")",
      "response.raise_for_status()",
      "print(response.text)",
    ];
  }

  const names = ["EHRBaseClient"];
  if (r.auth === "bearer") names.unshift("BearerAuth");
  if (body.some((l) => l.includes("CompositionFormat"))) names.splice(-1, 0, "CompositionFormat");

  const usesEnv = r.auth !== "none" || r.cookie;
  // Each entry is indented once, so the continuation lines of a multi-line
  // AQL string literal keep their original whitespace.
  const indented = body.map((entry) => `${BODY_INDENT}${entry}`);

  return [
    "# pip install oehrpy",
    "import asyncio",
    ...(usesEnv ? ["import os"] : []),
    "",
    `from oehrpy.client import ${names.sort().join(", ")}`,
    "",
    "",
    "async def main() -> None:",
    "    async with EHRBaseClient(",
    ...config.map((c) => `        ${c},`),
    "    ) as client:",
    ...indented,
    "",
    "",
    "asyncio.run(main())",
  ].join("\n");
}

function javascript(r: Normalised): string {
  const headers = r.headers.map(([k, v]) => `    ${quote(k)}: ${quote(v)},`);
  const lines: string[] = [];
  if (r.auth === "basic") {
    lines.push(
      "const credentials = Buffer.from(",
      "  `${process.env.CDR_USER}:${process.env.CDR_PASSWORD}`,",
      ').toString("base64");',
      "",
    );
    headers.push('    "Authorization": `Basic ${credentials}`,');
  }
  if (r.auth === "bearer") headers.push('    "Authorization": `Bearer ${process.env.CDR_TOKEN}`,');
  if (r.cookie) headers.push('    "Cookie": process.env.CDR_COOKIE,');

  lines.push(`const response = await fetch(${quote(r.url)}, {`, `  method: ${quote(r.method)},`);
  if (headers.length > 0) lines.push("  headers: {", ...headers, "  },");
  if (r.body !== null) {
    const json = parseJson(r.body);
    const body =
      json === undefined
        ? quote(r.body)
        : `JSON.stringify(${JSON.stringify(json, null, 2).replace(/\n/g, "\n  ")})`;
    lines.push(`  body: ${body},`);
  }
  lines.push("});", "if (!response.ok) throw new Error(`HTTP ${response.status}`);");
  lines.push("console.log(await response.text());");
  return lines.join("\n");
}

const GENERATORS: Record<SnippetLanguage, { comment: string; build: (r: Normalised) => string }> = {
  curl: { comment: "#", build: curl },
  oehrpy: { comment: "#", build: oehrpy },
  requests: { comment: "#", build: requests },
  fetch: { comment: "//", build: javascript },
};

export function generateSnippet(
  language: SnippetLanguage,
  request: SnippetRequest,
  options: SnippetOptions,
): string {
  const { comment, build } = GENERATORS[language];
  const code = build(normalise(request));
  return options.attribution ? `${comment} ${ATTRIBUTION}\n${code}` : code;
}
