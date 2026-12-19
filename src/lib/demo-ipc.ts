// Browser-only demo (OEH-182): replaces the Tauri backend with the synthetic
// dataset in demo-fixtures.ts, using the same `mockIPC` mechanism Storybook
// uses (storybook-tauri.ts). Nothing here makes a network request.
//
// Every `invoke()` command the app calls must either have a handler in
// `DEMO_COMMANDS` or be listed in `DESKTOP_ONLY_COMMANDS`; demo-ipc.test.ts
// scans the source and fails otherwise. Unknown commands throw instead of
// failing silently.

import { mockIPC } from "@tauri-apps/api/mocks";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type { AqlResult, SavedQuery } from "../stores/query";
import {
  allDemoVersions,
  DEMO_AQL_EXAMPLES,
  DEMO_EHRS,
  DEMO_PROFILE,
  DEMO_SAVED_QUERIES,
  DEMO_SYSTEM_ID,
  DEMO_TEMPLATES,
  findDemoEhr,
  type DemoEhr,
  type DemoVersion,
} from "./demo-fixtures";

type Args = Record<string, unknown>;
type Handler = (args: Args) => unknown;

const str = (v: unknown): string => (typeof v === "string" ? v : "");

/** Thrown for write operations: the demo data is read-only. */
function readOnly(what: string): never {
  throw new Error(`${what} is not available in the web demo (sample data is read-only).`);
}

/** Thrown for everything that needs the desktop app. */
function desktopOnly(what: string): never {
  throw new Error(`${what} is not available in the web demo. Install openEHR Explorer to use it.`);
}

function ehrOf(args: Args): DemoEhr {
  const ehr = findDemoEhr(str(args.ehrId));
  if (!ehr) throw new Error(`EHR ${str(args.ehrId)} not found`);
  return ehr;
}

function findComposition(args: Args) {
  const ehr = ehrOf(args);
  const full = str(args.compositionUid) || str(args.versionedObjectUid);
  const objectId = full.split("::")[0];
  const composition = ehr.compositions.find((c) => c.object_id === objectId);
  if (!composition) throw new Error(`Composition ${full} not found`);
  const version = full.includes("::")
    ? composition.versions.find((v) => v.version_id === full)
    : composition.versions[composition.versions.length - 1];
  if (!version) throw new Error(`Composition version ${full} not found`);
  return { ehr, composition, version };
}

function audit(v: DemoVersion) {
  return {
    change_type: v.change_type,
    committer_name: v.committer_name,
    time_committed: v.time_committed,
    description: v.description,
  };
}

function historyEntry(v: DemoVersion) {
  return {
    version_id: v.version_id,
    preceding_version_uid: v.preceding_version_uid,
    commit_audit: audit(v),
    time_committed: v.time_committed,
  };
}

/** Newest-first, like the CDR's revision history. */
const history = (versions: DemoVersion[], lifecycle = false) =>
  [...versions].reverse().map((v) => ({
    ...historyEntry(v),
    ...(lifecycle ? { lifecycle_state: "complete" } : {}),
  }));

function versionAtTime(versions: DemoVersion[], at: unknown): DemoVersion | null {
  if (typeof at !== "string") return versions[versions.length - 1] ?? null;
  const t = Date.parse(at);
  const hit = [...versions].reverse().find((v) => Date.parse(v.time_committed) <= t);
  return hit ?? null;
}

/** Flattens a composition body into FLAT-format key/value pairs (best effort). */
function toFlat(body: Record<string, unknown>, templateId: string): Record<string, unknown> {
  const flat: Record<string, unknown> = { "ctx/language": "en", "ctx/territory": "CH" };
  const root = templateId === "demo_vital_signs.v1" ? "vital_signs" : "problem_list";
  const content = (body.content as Record<string, unknown>[]) ?? [];
  const slug = (s: string) =>
    s
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_|_$/g, "");
  for (const entry of content) {
    const name = slug(String((entry.name as { value: string }).value));
    const visit = (node: unknown, path: string) => {
      if (!node || typeof node !== "object") return;
      const n = node as Record<string, unknown>;
      const value = n.value as Record<string, unknown> | undefined;
      if (n._type === "ELEMENT" && value) {
        const key = `${path}/${slug(String((n.name as { value: string }).value))}`;
        if (value._type === "DV_QUANTITY") {
          flat[`${key}|magnitude`] = value.magnitude;
          flat[`${key}|unit`] = value.units;
        } else if (value._type === "DV_CODED_TEXT") {
          const code = value.defining_code as {
            code_string: string;
            terminology_id: { value: string };
          };
          flat[`${key}|value`] = value.value;
          flat[`${key}|code`] = code.code_string;
          flat[`${key}|terminology`] = code.terminology_id.value;
        }
        return;
      }
      for (const child of [
        ...((n.events as unknown[]) ?? []),
        ...((n.items as unknown[]) ?? []),
        n.data,
      ]) {
        visit(child, path);
      }
    };
    const base =
      entry._type === "OBSERVATION" ? `${root}/${name}/any_event:0` : `${root}/${name}:0`;
    visit(entry.data, base);
  }
  return flat;
}

const normalizeAql = (q: string) => q.replace(/\s+/g, " ").trim().replace(/;$/, "").toLowerCase();

function runAql(query: string): AqlResult {
  const wanted = normalizeAql(query);
  const hit = DEMO_AQL_EXAMPLES.find((e) => normalizeAql(e.query) === wanted);
  if (!hit) {
    throw new Error(
      "The web demo can't evaluate AQL: it only replays the example queries. " +
        "Pick one from the saved queries list, or install openEHR Explorer to query your own CDR.",
    );
  }
  return hit.result;
}

let savedQueries: SavedQuery[] = [...DEMO_SAVED_QUERIES];

const DEMO_SETTINGS = {
  version: 1,
  terminology_server_url: null,
  check_updates_on_startup: false,
  analytics_enabled: false,
  analytics_consent_asked: true,
  tours_enabled: false,
  completed_tours: [],
  last_seen_version: "demo",
  last_launched_version: "demo",
  send_user_agent: false,
};

const DEMO_VERSION_INFO = {
  server_version: "demo",
  ehrbase_version: "demo",
  sdk_version: null,
  archie_version: null,
  jvm_version: null,
  os_version: null,
  postgres_version: null,
};

const countCompositions = () => DEMO_EHRS.reduce((n, e) => n + e.compositions.length, 0);

/** Commands with a demo implementation. */
export const DEMO_COMMANDS: Record<string, Handler> = {
  // --- app / settings / servers ---------------------------------------------
  get_app_version: () => "demo",
  get_linux_distro: () => null,
  get_settings: () => DEMO_SETTINGS,
  save_settings: (a) => a.settings,
  list_server_profiles: () => [DEMO_PROFILE],
  get_server_version: () => DEMO_VERSION_INFO,
  test_server_connection: () => "Connected to the demo CDR (sample data)",
  get_credential_backend: () => "encrypted_file",
  list_tx_servers: () => ({ servers: [], source: "bundled", fetched_at: 0 }),

  // --- dashboard / EHRs -------------------------------------------------------
  get_dashboard_counts: () => ({
    ehr_count: DEMO_EHRS.length,
    composition_count: countCompositions(),
    template_count: DEMO_TEMPLATES.length,
  }),
  list_ehrs: (a) => {
    const offset = Number(a.offset ?? 0);
    const limit = Number(a.limit ?? 20);
    const field = (str(a.sortBy) || "time_created") as "time_created" | "ehr_id" | "system_id";
    const dir = a.sortDir === "asc" ? 1 : -1;
    const key = (e: DemoEhr) => (field === "system_id" ? DEMO_SYSTEM_ID : e[field]);
    const sorted = [...DEMO_EHRS].sort((x, y) => dir * key(x).localeCompare(key(y)));
    const page = sorted.slice(offset, offset + limit);
    return {
      ehrs: page.map((e) => ({
        ehr_id: e.ehr_id,
        system_id: DEMO_SYSTEM_ID,
        time_created: e.time_created,
        subject_id: e.subject_id,
      })),
      total: DEMO_EHRS.length,
      offset,
      limit,
      sort_applied: true,
      has_more: offset + limit < DEMO_EHRS.length,
    };
  },
  get_ehr_detail: (a) => {
    const e = ehrOf(a);
    return {
      ehr_id: e.ehr_id,
      system_id: DEMO_SYSTEM_ID,
      time_created: e.time_created,
      is_modifiable: e.is_modifiable,
      is_queryable: e.is_queryable,
      subject_id: e.subject_id,
      subject_namespace: e.subject_namespace,
      compositions: e.compositions.map((c) => {
        const v = c.versions[c.versions.length - 1];
        return {
          uid: v.version_id,
          template_id: c.template_id,
          name: c.name,
          composer: c.composer,
          time_committed: v.time_committed,
        };
      }),
    };
  },
  search_ehrs: (a) => {
    const c = (a.criteria ?? {}) as Record<string, unknown>;
    const results = DEMO_EHRS.filter(
      (e) =>
        (!c.ehr_id_prefix || e.ehr_id.startsWith(str(c.ehr_id_prefix))) &&
        (!c.subject_id || e.subject_id.includes(str(c.subject_id))) &&
        (!c.subject_namespace || e.subject_namespace === c.subject_namespace) &&
        (!c.system_id || DEMO_SYSTEM_ID === c.system_id) &&
        (c.modifiable === undefined || e.is_modifiable === c.modifiable) &&
        (c.has_compositions === undefined || e.compositions.length > 0 === c.has_compositions) &&
        (c.has_directory === undefined || e.directory_versions.length > 0 === c.has_directory) &&
        (!c.created_on || e.time_created.startsWith(str(c.created_on))) &&
        (!c.created_after || e.time_created >= str(c.created_after)) &&
        (!c.created_before || e.time_created <= str(c.created_before)),
    ).map((e) => ({
      ehr_id: e.ehr_id,
      time_created: e.time_created,
      subject_id: e.subject_id,
      subject_namespace: e.subject_namespace,
      is_modifiable: e.is_modifiable,
      is_queryable: e.is_queryable,
      system_id: DEMO_SYSTEM_ID,
    }));
    return { results, total: results.length, limit_reached: false };
  },

  // --- EHR_STATUS / DIRECTORY ------------------------------------------------
  get_ehr_status: (a) => versionAtTime(ehrOf(a).status_versions, a.versionAtTime)?.body ?? null,
  get_ehr_status_versions: (a) => history(ehrOf(a).status_versions),
  get_ehr_status_version: (a) =>
    ehrOf(a).status_versions.find((v) => v.version_id === a.versionUid)?.body ?? null,
  get_ehr_status_version_contribution: (a) =>
    ehrOf(a).status_versions.find((v) => v.version_id === a.versionUid)?.contribution_uid ?? null,
  get_directory: (a) => versionAtTime(ehrOf(a).directory_versions, a.versionAtTime)?.body ?? null,
  get_directory_versions: (a) => history(ehrOf(a).directory_versions),
  get_directory_version: (a) =>
    ehrOf(a).directory_versions.find((v) => v.version_id === a.versionUid)?.body ?? null,
  get_directory_version_contribution: (a) =>
    ehrOf(a).directory_versions.find((v) => v.version_id === a.versionUid)?.contribution_uid ??
    null,

  // --- compositions / contributions -----------------------------------------
  get_composition: (a) => findComposition(a).version.body,
  get_composition_flat: (a) => {
    const { composition, version } = findComposition(a);
    return toFlat(version.body, composition.template_id);
  },
  get_composition_versions: (a) => history(findComposition(a).composition.versions, true),
  get_composition_version_contribution: (a) =>
    findComposition(a).composition.versions.find((v) => v.version_id === a.versionUid)
      ?.contribution_uid ?? null,
  get_contribution: (a) => {
    const uidWanted = str(a.contributionUid);
    const v = ehrOf(a)
      .status_versions.concat(
        ehrOf(a).directory_versions,
        ehrOf(a).compositions.flatMap((c) => c.versions),
      )
      .find((x) => x.contribution_uid === uidWanted);
    if (!v) throw new Error(`Contribution ${uidWanted} not found`);
    const siblings = allDemoVersions().filter((x) => x.contribution_uid === uidWanted);
    return {
      contribution_uid: uidWanted,
      audit: { system_id: DEMO_SYSTEM_ID, ...audit(v) },
      versions: siblings.map((s) => ({ id: s.version_id, version_type: "ORIGINAL_VERSION" })),
    };
  },
  validate_composition: () => ({ valid: true, errors: [] }),

  // --- templates ---------------------------------------------------------------
  list_templates: () =>
    DEMO_TEMPLATES.map((t) => ({
      template_id: t.template_id,
      concept: t.concept,
      archetype_id: t.archetype_id,
      created_timestamp: t.created_timestamp,
    })),
  get_web_template: (a) => requireTemplate(a).web_template,
  get_template_opt: (a) => requireTemplate(a).opt,
  get_template_example: (a) => JSON.stringify(requireTemplate(a).flat_example, null, 2),
  get_term_bindings: (a) =>
    requireTemplate(a).term_bindings.map((b) => ({
      terminology: b.terminology,
      code: b.code,
      node_id: b.path,
    })),
  get_template_tags: () => ({}),
  list_template_ids_by_tags: () => [],

  // --- terminology: needs a live terminology server -----------------------
  lookup_code: () => null,

  // --- AQL --------------------------------------------------------------------
  execute_aql: (a) => runAql(str(a.query)),
  list_stored_queries: () => [],
  list_saved_queries: () => savedQueries,
  // Saved queries live in memory only: they vanish on reload.
  save_query: (a) => {
    const q = a.query as SavedQuery;
    savedQueries = [...savedQueries.filter((s) => s.id !== q.id), q];
    return savedQueries;
  },
  delete_saved_query: (a) => {
    savedQueries = savedQueries.filter((s) => s.id !== a.id);
    return savedQueries;
  },
};

function requireTemplate(a: Args) {
  const t = DEMO_TEMPLATES.find((x) => x.template_id === a.templateId);
  if (!t) throw new Error(`Template ${str(a.templateId)} not found`);
  return t;
}

/**
 * Commands that cannot work in the browser (writes against a CDR, keychain,
 * file system, updater, terminology servers, server profile management). They
 * throw a clear "not available in the web demo" error when called.
 */
export const DESKTOP_ONLY_COMMANDS: Record<string, string> = {
  // Writes — the sample data is read-only.
  create_composition: "Creating compositions",
  update_composition: "Editing compositions",
  delete_composition: "Deleting compositions",
  restore_composition: "Restoring compositions",
  create_ehr: "Creating EHRs",
  delete_ehr: "Deleting EHRs",
  update_ehr_status: "Editing the EHR status",
  create_directory: "Creating a directory",
  update_directory: "Editing the directory",
  delete_directory: "Deleting the directory",
  upload_template: "Uploading templates",
  delete_template: "Deleting templates",
  retire_template: "Retiring templates",
  unretire_template: "Retiring templates",
  parse_opt_template_id: "Uploading templates",
  // Server profiles, credentials and connections (keychain, real network).
  save_server_profile: "Adding server profiles",
  delete_server_profile: "Deleting server profiles",
  set_default_server_profile: "Changing the default server",
  test_unsaved_connection: "Testing server connections",
  detect_server_type: "Detecting the server type",
  can_self_update: "Updating the app",
  get_config_dir: "Showing the config folder",
  // Terminology servers (network).
  test_tx_server: "Testing terminology servers",
  describe_code: "Terminology lookups",
  expand_valueset: "Terminology lookups",
  validate_code: "Terminology lookups",
  test_subsumption: "Terminology lookups",
  // Stored queries live on the CDR.
  execute_stored_query: "Stored queries",
  get_stored_query_definition: "Stored queries",
  // Composition state is a Better Platform feature.
  get_composition_state: "Composition state",
};

function handle(cmd: string, payload?: InvokeArgs): unknown {
  const args = (payload ?? {}) as Args;
  // Aptabase analytics: the demo sends nothing.
  if (cmd === "plugin:aptabase|track_event") return null;
  // opener plugin: opening a link is the one thing the browser can do.
  if (cmd === "plugin:opener|open_url") {
    window.open(str(args.url), "_blank", "noopener,noreferrer");
    return null;
  }
  // deep-link plugin: the demo is never launched from an openehr-explorer:// link.
  if (cmd === "plugin:deep-link|get_current") return null;
  if (cmd.startsWith("plugin:")) desktopOnly(cmd.slice("plugin:".length).split("|")[0]);

  const impl = DEMO_COMMANDS[cmd];
  if (impl) return impl(args);
  const label = DESKTOP_ONLY_COMMANDS[cmd];
  if (label) {
    if (/^(create|update|delete|restore|upload|retire|unretire)_/.test(cmd)) readOnly(label);
    desktopOnly(label);
  }
  throw new Error(`"${cmd}" is not available in the web demo.`);
}

/** Installs the IPC mock. Call before the app mounts. */
export function installDemoBackend(): void {
  mockIPC(handle, { shouldMockEvents: true });
}
