import type { ServerProfile } from "../stores/server";

type ServerType = ServerProfile["server_type"];

export const EXAMPLE_FORMATS = ["JSON", "XML", "FLAT", "STRUCTURED"] as const;
export const EXAMPLE_TYPES = ["input", "output"] as const;
export const EXAMPLE_DETAIL_LEVELS = ["required", "medium", "complete"] as const;

export type ExampleFormat = (typeof EXAMPLE_FORMATS)[number];
export type ExampleType = (typeof EXAMPLE_TYPES)[number];
export type ExampleDetailLevel = (typeof EXAMPLE_DETAIL_LEVELS)[number];

export interface ExampleOptions {
  format: ExampleFormat;
  type: ExampleType;
  detailLevel: ExampleDetailLevel;
}

/** What the composition form has always asked for. */
export const DEFAULT_EXAMPLE_OPTIONS: ExampleOptions = {
  format: "FLAT",
  type: "input",
  detailLevel: "medium",
};

/** Which options a server type can honour, and a short note when it can't take them all. */
export interface ExampleSupport {
  formats: readonly ExampleFormat[];
  detailLevel: boolean;
  note: string | null;
}

/**
 * Better answers `/definition/.../example` with 404 and serves examples from its own
 * endpoint (`/rest/v1/template/{id}/example?format=&exampleFilter=`, ADR-0030), which
 * has no detail level and, per its API, offers FLAT and STRUCTURED. The other server
 * types follow the ITS-REST Definition API, so every option is offered and a CDR that
 * rejects one reports it (the tab shows that error).
 */
export function exampleSupport(serverType: ServerType | undefined): ExampleSupport {
  if (serverType === "better_platform") {
    return {
      formats: ["FLAT", "STRUCTURED"],
      detailLevel: false,
      note: "Better's example endpoint offers FLAT and STRUCTURED, and has no detail level.",
    };
  }
  return { formats: EXAMPLE_FORMATS, detailLevel: true, note: null };
}

/** Syntax of the example body, which picks the viewer. */
export function exampleSyntax(format: ExampleFormat): "json" | "xml" {
  return format === "XML" ? "xml" : "json";
}

const storageKey = (serverId: string) => `template_example_options_${serverId}`;

function oneOf<T extends string>(allowed: readonly T[], value: unknown, fallback: T): T {
  return allowed.includes(value as T) ? (value as T) : fallback;
}

/** Last options used on this server profile, with anything missing or stale defaulted. */
export function loadExampleOptions(
  serverId: string,
  storage: Storage = localStorage,
): ExampleOptions {
  let saved: Record<string, unknown> = {};
  try {
    saved = JSON.parse(storage.getItem(storageKey(serverId)) ?? "{}") ?? {};
  } catch {
    // Corrupt value: fall back to the defaults.
  }
  return {
    format: oneOf(EXAMPLE_FORMATS, saved.format, DEFAULT_EXAMPLE_OPTIONS.format),
    type: oneOf(EXAMPLE_TYPES, saved.type, DEFAULT_EXAMPLE_OPTIONS.type),
    detailLevel: oneOf(
      EXAMPLE_DETAIL_LEVELS,
      saved.detailLevel,
      DEFAULT_EXAMPLE_OPTIONS.detailLevel,
    ),
  };
}

export function saveExampleOptions(
  serverId: string,
  options: ExampleOptions,
  storage: Storage = localStorage,
): void {
  try {
    storage.setItem(storageKey(serverId), JSON.stringify(options));
  } catch {
    // Storage full or unavailable: remembering options is best-effort.
  }
}

/** Keeps saved options inside what the server supports (e.g. XML saved, then Better chosen). */
export function clampToSupport(options: ExampleOptions, support: ExampleSupport): ExampleOptions {
  return support.formats.includes(options.format)
    ? options
    : { ...options, format: support.formats[0] };
}

/** Number of lines in an example body, for the viewer header. */
export function countLines(text: string): number {
  return text ? text.split("\n").length : 0;
}

/** Re-indent a JSON body for display; anything that doesn't parse is returned as is. */
export function prettyJson(body: string): string {
  try {
    return JSON.stringify(JSON.parse(body), null, 2);
  } catch {
    return body;
  }
}
