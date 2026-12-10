// One synthetic dataset shared by the browser-only demo (`/try`, see
// demo-ipc.ts) and Storybook (storybook-fixtures.ts re-exports from here), so
// the two can't drift apart. Synthetic data only — no real patients, servers
// or credentials.

import type { ServerProfile, ServerVersionInfo } from "../stores/server";
import type { AqlResult, SavedQuery } from "../stores/query";

export const DEMO_SERVER_ID = "demo-cdr";
export const DEMO_SYSTEM_ID = "demo.openehr-explorer.dev";

export const SAMPLE_EHRBASE_PROFILE: ServerProfile = {
  id: "profile-ehrbase",
  name: "EhrBase Sandkiste",
  base_url: "https://sandbox.ehrbase.org/ehrbase",
  server_type: "ehrbase",
  auth_method: { type: "basic", username: "ehrbase-user", has_password: true },
  admin_auth_method: null,
  terminology_url: null,
  api_path_prefix: null,
  credential_backend: "encrypted_file",
  is_default: true,
};

// For EHRBase specifically, the backend mirrors ehrbase_version into
// server_version too (see get_server_version in server.rs).
export const SAMPLE_EHRBASE_VERSION: ServerVersionInfo = {
  server_version: "2.33.0",
  ehrbase_version: "2.33.0",
  sdk_version: null,
  archie_version: null,
  jvm_version: null,
  os_version: null,
  postgres_version: null,
};

export const DEMO_PROFILE: ServerProfile = {
  id: DEMO_SERVER_ID,
  name: "Demo CDR (sample data)",
  base_url: "https://demo.invalid/ehrbase",
  server_type: "ehrbase",
  auth_method: { type: "none" },
  admin_auth_method: null,
  terminology_url: null,
  api_path_prefix: null,
  credential_backend: "encrypted_file",
  is_default: true,
};

/**
 * A trimmed but realistic openEHR-shaped fragment: an OBSERVATION with a
 * coded finding (DV_CODED_TEXT, external terminology) and two DV_QUANTITY
 * values.
 */
export const SAMPLE_COMPOSITION = bloodPressureObservation(120, 80, "2026-08-27T09:00:00Z");

function bloodPressureObservation(systolic: number, diastolic: number, origin: string) {
  return {
    _type: "OBSERVATION",
    archetype_node_id: "openEHR-EHR-OBSERVATION.blood_pressure.v2",
    name: { value: "Blood pressure" },
    data: {
      _type: "HISTORY",
      origin: { value: origin },
      events: [
        {
          _type: "POINT_EVENT",
          archetype_node_id: "at0006",
          name: { value: "Any event" },
          data: {
            _type: "ITEM_TREE",
            items: [
              {
                _type: "ELEMENT",
                archetype_node_id: "at0004",
                name: { value: "Systolic" },
                value: { _type: "DV_QUANTITY", magnitude: systolic, units: "mm[Hg]" },
              },
              {
                _type: "ELEMENT",
                archetype_node_id: "at0005",
                name: { value: "Diastolic" },
                value: { _type: "DV_QUANTITY", magnitude: diastolic, units: "mm[Hg]" },
              },
              {
                _type: "ELEMENT",
                archetype_node_id: "at1000",
                name: { value: "Position" },
                value: {
                  _type: "DV_CODED_TEXT",
                  value: "Standing",
                  defining_code: {
                    terminology_id: { value: "SNOMED-CT" },
                    code_string: "10904000",
                  },
                },
              },
            ],
          },
        },
      ],
    },
  };
}

// ---------------------------------------------------------------------------
// EHRs
// ---------------------------------------------------------------------------

export interface DemoVersion {
  /** Full version uid, e.g. `<object>::<system>::2`. */
  version_id: string;
  preceding_version_uid: string | null;
  change_type: "creation" | "modification";
  committer_name: string;
  time_committed: string;
  description: string;
  contribution_uid: string;
  /** Free-form body of this version (composition, EHR_STATUS or FOLDER). */
  body: Record<string, unknown>;
}

export interface DemoComposition {
  object_id: string;
  template_id: string;
  name: string;
  composer: string;
  /** Oldest first. The last entry is the current version. */
  versions: DemoVersion[];
}

export interface DemoEhr {
  ehr_id: string;
  time_created: string;
  subject_id: string;
  subject_namespace: string;
  is_modifiable: boolean;
  is_queryable: boolean;
  status_versions: DemoVersion[];
  directory_versions: DemoVersion[];
  compositions: DemoComposition[];
}

const uid = (n: number) => `00000000-0000-4000-8000-${String(n).padStart(12, "0")}`;
const versionUid = (objectId: string, n: number) => `${objectId}::${DEMO_SYSTEM_ID}::${n}`;

function vitalSigns(
  uidFull: string,
  composer: string,
  time: string,
  systolic: number,
  diastolic: number,
  pulse: number,
) {
  return {
    _type: "COMPOSITION",
    name: { value: "Vital signs" },
    uid: { _type: "OBJECT_VERSION_ID", value: uidFull },
    archetype_node_id: "openEHR-EHR-COMPOSITION.encounter.v1",
    language: { terminology_id: { value: "ISO_639-1" }, code_string: "en" },
    territory: { terminology_id: { value: "ISO_3166-1" }, code_string: "CH" },
    category: {
      _type: "DV_CODED_TEXT",
      value: "event",
      defining_code: { terminology_id: { value: "openehr" }, code_string: "433" },
    },
    composer: { _type: "PARTY_IDENTIFIED", name: composer },
    context: {
      start_time: { value: time },
      setting: {
        value: "primary medical care",
        defining_code: { terminology_id: { value: "openehr" }, code_string: "228" },
      },
    },
    content: [
      bloodPressureObservation(systolic, diastolic, time),
      {
        _type: "OBSERVATION",
        archetype_node_id: "openEHR-EHR-OBSERVATION.pulse.v2",
        name: { value: "Pulse/Heart beat" },
        data: {
          _type: "HISTORY",
          origin: { value: time },
          events: [
            {
              _type: "POINT_EVENT",
              archetype_node_id: "at0002",
              name: { value: "Any event" },
              data: {
                _type: "ITEM_TREE",
                items: [
                  {
                    _type: "ELEMENT",
                    archetype_node_id: "at0004",
                    name: { value: "Rate" },
                    value: { _type: "DV_QUANTITY", magnitude: pulse, units: "/min" },
                  },
                ],
              },
            },
          ],
        },
      },
    ],
  };
}

function problemList(
  uidFull: string,
  composer: string,
  time: string,
  problem: string,
  code: string,
) {
  return {
    _type: "COMPOSITION",
    name: { value: "Problem list" },
    uid: { _type: "OBJECT_VERSION_ID", value: uidFull },
    archetype_node_id: "openEHR-EHR-COMPOSITION.problem_list.v1",
    language: { terminology_id: { value: "ISO_639-1" }, code_string: "en" },
    territory: { terminology_id: { value: "ISO_3166-1" }, code_string: "CH" },
    category: {
      _type: "DV_CODED_TEXT",
      value: "persistent",
      defining_code: { terminology_id: { value: "openehr" }, code_string: "431" },
    },
    composer: { _type: "PARTY_IDENTIFIED", name: composer },
    context: { start_time: { value: time } },
    content: [
      {
        _type: "EVALUATION",
        archetype_node_id: "openEHR-EHR-EVALUATION.problem_diagnosis.v1",
        name: { value: "Problem/Diagnosis" },
        data: {
          _type: "ITEM_TREE",
          items: [
            {
              _type: "ELEMENT",
              archetype_node_id: "at0002",
              name: { value: "Problem/Diagnosis name" },
              value: {
                _type: "DV_CODED_TEXT",
                value: problem,
                defining_code: {
                  terminology_id: { value: "SNOMED-CT" },
                  code_string: code,
                },
              },
            },
          ],
        },
      },
    ],
  };
}

function version(
  objectId: string,
  n: number,
  time: string,
  committer: string,
  description: string,
  body: Record<string, unknown>,
  contributionN: number,
): DemoVersion {
  return {
    version_id: versionUid(objectId, n),
    preceding_version_uid: n > 1 ? versionUid(objectId, n - 1) : null,
    change_type: n > 1 ? "modification" : "creation",
    committer_name: committer,
    time_committed: time,
    description,
    contribution_uid: uid(9000 + contributionN),
    body,
  };
}

function statusBody(subject: string, queryable: boolean, modifiable: boolean) {
  return {
    _type: "EHR_STATUS",
    archetype_node_id: "openEHR-EHR-EHR_STATUS.generic.v1",
    name: { value: "EHR Status" },
    subject: {
      external_ref: {
        id: { _type: "GENERIC_ID", value: subject, scheme: "demo-mrn" },
        namespace: "demo-mrn",
        type: "PERSON",
      },
    },
    is_queryable: queryable,
    is_modifiable: modifiable,
  };
}

function directoryBody(label: string, compositionIds: string[]) {
  return {
    _type: "FOLDER",
    archetype_node_id: "openEHR-EHR-FOLDER.generic.v1",
    name: { value: "root" },
    folders: [
      {
        _type: "FOLDER",
        archetype_node_id: "openEHR-EHR-FOLDER.generic.v1",
        name: { value: label },
        items: compositionIds.map((id) => ({
          _type: "OBJECT_REF",
          namespace: "local",
          type: "COMPOSITION",
          id: { _type: "OBJECT_VERSION_ID", value: id },
        })),
      },
    ],
  };
}

interface EhrSeed {
  n: number;
  created: string;
  subject: string;
  queryable?: boolean;
  modifiable?: boolean;
  comps: {
    kind: "vital" | "problem";
    id: number;
    time: string;
    composer: string;
    vals: number[];
    revised?: number[];
    problem?: [string, string];
  }[];
  directory?: boolean;
}

function buildEhr(seed: EhrSeed): DemoEhr {
  const ehrId = uid(seed.n * 100);
  const queryable = seed.queryable ?? true;
  const modifiable = seed.modifiable ?? true;
  let contrib = seed.n * 10;
  const compositions: DemoComposition[] = seed.comps.map((c) => {
    const objectId = uid(seed.n * 100 + c.id);
    const mk = (n: number, vals: number[], time: string, description: string) => {
      const body =
        c.kind === "vital"
          ? vitalSigns(versionUid(objectId, n), c.composer, time, vals[0], vals[1], vals[2])
          : problemList(
              versionUid(objectId, n),
              c.composer,
              time,
              c.problem?.[0] ?? "Hypertension",
              c.problem?.[1] ?? "38341003",
            );
      return version(objectId, n, time, c.composer, description, body, ++contrib);
    };
    const versions = [mk(1, c.vals, c.time, "Initial entry")];
    if (c.revised) {
      const revisedTime = c.time.replace(/T.*$/, "T16:30:00Z");
      versions.push(mk(2, c.revised, revisedTime, "Corrected measurement"));
    }
    return {
      object_id: objectId,
      template_id: c.kind === "vital" ? "demo_vital_signs.v1" : "demo_problem_list.v1",
      name: c.kind === "vital" ? "Vital signs" : "Problem list",
      composer: c.composer,
      versions,
    };
  });
  const statusId = uid(seed.n * 100 + 90);
  const dirId = uid(seed.n * 100 + 91);
  return {
    ehr_id: ehrId,
    time_created: seed.created,
    subject_id: seed.subject,
    subject_namespace: "demo-mrn",
    is_modifiable: modifiable,
    is_queryable: queryable,
    status_versions: [
      version(
        statusId,
        1,
        seed.created,
        "Demo Admin",
        "EHR created",
        statusBody(seed.subject, queryable, modifiable),
        ++contrib,
      ),
    ],
    directory_versions: seed.directory
      ? [
          version(
            dirId,
            1,
            seed.created,
            "Demo Admin",
            "Directory created",
            directoryBody(
              "Encounters 2026",
              compositions.map((c) => c.versions[c.versions.length - 1].version_id),
            ),
            ++contrib,
          ),
        ]
      : [],
    compositions,
  };
}

export const DEMO_EHRS: DemoEhr[] = [
  buildEhr({
    n: 1,
    created: "2026-03-02T08:15:00Z",
    subject: "DEMO-0001",
    directory: true,
    comps: [
      {
        kind: "vital",
        id: 1,
        time: "2026-03-02T09:00:00Z",
        composer: "Dr. Ada Example",
        vals: [142, 91, 78],
        revised: [132, 86, 78],
      },
      {
        kind: "vital",
        id: 2,
        time: "2026-06-14T10:20:00Z",
        composer: "Dr. Ada Example",
        vals: [128, 82, 72],
      },
      {
        kind: "problem",
        id: 3,
        time: "2026-03-02T09:30:00Z",
        composer: "Dr. Ada Example",
        vals: [],
        problem: ["Hypertension", "38341003"],
      },
    ],
  }),
  buildEhr({
    n: 2,
    created: "2026-04-18T11:40:00Z",
    subject: "DEMO-0002",
    directory: true,
    comps: [
      {
        kind: "vital",
        id: 1,
        time: "2026-04-18T12:00:00Z",
        composer: "Dr. Ben Sample",
        vals: [118, 76, 64],
      },
      {
        kind: "problem",
        id: 2,
        time: "2026-04-18T12:15:00Z",
        composer: "Dr. Ben Sample",
        vals: [],
        problem: ["Type 2 diabetes mellitus", "44054006"],
      },
    ],
  }),
  buildEhr({
    n: 3,
    created: "2026-07-09T07:05:00Z",
    subject: "DEMO-0003",
    comps: [
      {
        kind: "vital",
        id: 1,
        time: "2026-07-09T07:30:00Z",
        composer: "Dr. Ada Example",
        vals: [105, 68, 88],
      },
    ],
  }),
  buildEhr({
    n: 4,
    created: "2026-09-21T14:25:00Z",
    subject: "DEMO-0004",
    queryable: false,
    modifiable: false,
    comps: [],
  }),
];

export function findDemoEhr(ehrId: string): DemoEhr | undefined {
  return DEMO_EHRS.find((e) => e.ehr_id === ehrId);
}

export function allDemoVersions(): DemoVersion[] {
  return DEMO_EHRS.flatMap((e) => [
    ...e.status_versions,
    ...e.directory_versions,
    ...e.compositions.flatMap((c) => c.versions),
  ]);
}

// ---------------------------------------------------------------------------
// Templates
// ---------------------------------------------------------------------------

export interface DemoTemplate {
  template_id: string;
  concept: string;
  archetype_id: string;
  created_timestamp: string;
  web_template: Record<string, unknown>;
  opt: string;
  flat_example: Record<string, unknown>;
  term_bindings: { terminology: string; code: string; path: string }[];
}

function opt(templateId: string, concept: string, archetypeId: string): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<template xmlns="http://schemas.openehr.org/v1">
  <language>
    <terminology_id><value>ISO_639-1</value></terminology_id>
    <code_string>en</code_string>
  </language>
  <description>
    <original_author id="name">Demo author (synthetic)</original_author>
    <lifecycle_state>Initial</lifecycle_state>
  </description>
  <uid><value>${uid(7)}</value></uid>
  <template_id><value>${templateId}</value></template_id>
  <concept>${concept}</concept>
  <definition>
    <rm_type_name>COMPOSITION</rm_type_name>
    <node_id>${archetypeId}</node_id>
  </definition>
</template>
`;
}

const quantityNode = (id: string, name: string, nodeId: string, unit: string) => ({
  id,
  name,
  localizedName: name,
  rmType: "DV_QUANTITY",
  nodeId,
  min: 0,
  max: 1,
  aqlPath: "",
  inputs: [
    { suffix: "magnitude", type: "DECIMAL" },
    { suffix: "unit", type: "CODED_TEXT", list: [{ value: unit, label: unit }] },
  ],
});

const VITAL_SIGNS_WEB_TEMPLATE = {
  templateId: "demo_vital_signs.v1",
  version: "2.3",
  defaultLanguage: "en",
  languages: ["en"],
  tree: {
    id: "vital_signs",
    name: "Vital signs",
    localizedName: "Vital signs",
    rmType: "COMPOSITION",
    nodeId: "openEHR-EHR-COMPOSITION.encounter.v1",
    min: 1,
    max: 1,
    aqlPath: "",
    children: [
      {
        id: "blood_pressure",
        name: "Blood pressure",
        localizedName: "Blood pressure",
        rmType: "OBSERVATION",
        nodeId: "openEHR-EHR-OBSERVATION.blood_pressure.v2",
        min: 0,
        max: 1,
        aqlPath: "/content[openEHR-EHR-OBSERVATION.blood_pressure.v2]",
        children: [
          {
            id: "any_event",
            name: "Any event",
            localizedName: "Any event",
            rmType: "EVENT",
            nodeId: "at0006",
            min: 0,
            max: -1,
            aqlPath: "",
            children: [
              quantityNode("systolic", "Systolic", "at0004", "mm[Hg]"),
              quantityNode("diastolic", "Diastolic", "at0005", "mm[Hg]"),
            ],
          },
        ],
      },
      {
        id: "pulse",
        name: "Pulse/Heart beat",
        localizedName: "Pulse/Heart beat",
        rmType: "OBSERVATION",
        nodeId: "openEHR-EHR-OBSERVATION.pulse.v2",
        min: 0,
        max: 1,
        aqlPath: "/content[openEHR-EHR-OBSERVATION.pulse.v2]",
        children: [
          {
            id: "any_event",
            name: "Any event",
            localizedName: "Any event",
            rmType: "EVENT",
            nodeId: "at0002",
            min: 0,
            max: -1,
            aqlPath: "",
            children: [quantityNode("rate", "Rate", "at0004", "/min")],
          },
        ],
      },
    ],
  },
};

const PROBLEM_LIST_WEB_TEMPLATE = {
  templateId: "demo_problem_list.v1",
  version: "2.3",
  defaultLanguage: "en",
  languages: ["en"],
  tree: {
    id: "problem_list",
    name: "Problem list",
    localizedName: "Problem list",
    rmType: "COMPOSITION",
    nodeId: "openEHR-EHR-COMPOSITION.problem_list.v1",
    min: 1,
    max: 1,
    aqlPath: "",
    children: [
      {
        id: "problem_diagnosis",
        name: "Problem/Diagnosis",
        localizedName: "Problem/Diagnosis",
        rmType: "EVALUATION",
        nodeId: "openEHR-EHR-EVALUATION.problem_diagnosis.v1",
        min: 0,
        max: -1,
        aqlPath: "/content[openEHR-EHR-EVALUATION.problem_diagnosis.v1]",
        children: [
          {
            id: "problem_diagnosis_name",
            name: "Problem/Diagnosis name",
            localizedName: "Problem/Diagnosis name",
            rmType: "DV_CODED_TEXT",
            nodeId: "at0002",
            min: 1,
            max: 1,
            aqlPath: "",
            inputs: [{ type: "CODED_TEXT" }],
          },
        ],
      },
    ],
  },
};

export const DEMO_TEMPLATES: DemoTemplate[] = [
  {
    template_id: "demo_vital_signs.v1",
    concept: "Vital signs",
    archetype_id: "openEHR-EHR-COMPOSITION.encounter.v1",
    created_timestamp: "2026-02-20T10:00:00Z",
    web_template: VITAL_SIGNS_WEB_TEMPLATE,
    opt: opt("demo_vital_signs.v1", "Vital signs", "openEHR-EHR-COMPOSITION.encounter.v1"),
    flat_example: {
      "ctx/language": "en",
      "ctx/territory": "CH",
      "vital_signs/blood_pressure/any_event:0/systolic|magnitude": 120,
      "vital_signs/blood_pressure/any_event:0/systolic|unit": "mm[Hg]",
      "vital_signs/blood_pressure/any_event:0/diastolic|magnitude": 80,
      "vital_signs/blood_pressure/any_event:0/diastolic|unit": "mm[Hg]",
      "vital_signs/pulse/any_event:0/rate|magnitude": 70,
      "vital_signs/pulse/any_event:0/rate|unit": "/min",
    },
    term_bindings: [],
  },
  {
    template_id: "demo_problem_list.v1",
    concept: "Problem list",
    archetype_id: "openEHR-EHR-COMPOSITION.problem_list.v1",
    created_timestamp: "2026-02-21T10:00:00Z",
    web_template: PROBLEM_LIST_WEB_TEMPLATE,
    opt: opt("demo_problem_list.v1", "Problem list", "openEHR-EHR-COMPOSITION.problem_list.v1"),
    flat_example: {
      "ctx/language": "en",
      "ctx/territory": "CH",
      "problem_list/problem_diagnosis:0/problem_diagnosis_name|code": "38341003",
      "problem_list/problem_diagnosis:0/problem_diagnosis_name|value": "Hypertension",
      "problem_list/problem_diagnosis:0/problem_diagnosis_name|terminology": "SNOMED-CT",
    },
    term_bindings: [
      {
        terminology: "SNOMED-CT",
        code: "38341003",
        path: "/content[openEHR-EHR-EVALUATION.problem_diagnosis.v1]/data/items[at0002]",
      },
    ],
  },
];

// ---------------------------------------------------------------------------
// AQL — pre-recorded results for the example queries
// ---------------------------------------------------------------------------

export interface DemoAqlExample {
  name: string;
  query: string;
  result: AqlResult;
}

const comp = (e: DemoEhr, c: DemoComposition) => ({
  ehr: e.ehr_id,
  uid: c.versions[c.versions.length - 1].version_id,
  c,
});
const ALL_COMPS = DEMO_EHRS.flatMap((e) => e.compositions.map((c) => comp(e, c)));
const vitalComps = ALL_COMPS.filter((x) => x.c.template_id === "demo_vital_signs.v1");

function bpOf(c: DemoComposition): [number, number, number] {
  const body = c.versions[c.versions.length - 1].body as ReturnType<typeof vitalSigns>;
  const bp = body.content[0] as ReturnType<typeof bloodPressureObservation>;
  const items = bp.data.events[0].data.items;
  const pulse = body.content[1] as {
    data: { events: { data: { items: { value: { magnitude: number } }[] } }[] };
  };
  return [
    (items[0].value as { magnitude: number }).magnitude,
    (items[1].value as { magnitude: number }).magnitude,
    pulse.data.events[0].data.items[0].value.magnitude,
  ];
}

const timing = (ms: number) => ms;

export const DEFAULT_DEMO_QUERY =
  "SELECT e/ehr_id/value, c/uid/value, c/name/value\nFROM EHR e\nCONTAINS COMPOSITION c\nLIMIT 20";

export const DEMO_AQL_EXAMPLES: DemoAqlExample[] = [
  {
    name: "All compositions",
    query: DEFAULT_DEMO_QUERY,
    result: {
      columns: [
        { name: "#0", path: "e/ehr_id/value" },
        { name: "#1", path: "c/uid/value" },
        { name: "#2", path: "c/name/value" },
      ],
      rows: ALL_COMPS.map((x) => [x.ehr, x.uid, x.c.name]),
      total_count: ALL_COMPS.length,
      execution_time_ms: timing(42),
    },
  },
  {
    name: "Blood pressure readings",
    query: `SELECT e/ehr_id/value AS ehr,
  c/context/start_time/value AS time,
  o/data[at0001]/events[at0006]/data[at0003]/items[at0004]/value/magnitude AS systolic,
  o/data[at0001]/events[at0006]/data[at0003]/items[at0005]/value/magnitude AS diastolic
FROM EHR e
CONTAINS COMPOSITION c
CONTAINS OBSERVATION o[openEHR-EHR-OBSERVATION.blood_pressure.v2]
ORDER BY time DESC`,
    result: {
      columns: [
        { name: "ehr", path: "e/ehr_id/value" },
        { name: "time", path: "c/context/start_time/value" },
        { name: "systolic", path: null },
        { name: "diastolic", path: null },
      ],
      rows: vitalComps
        .map((x) => {
          const body = x.c.versions[x.c.versions.length - 1].body as {
            context: { start_time: { value: string } };
          };
          const [s, d] = bpOf(x.c);
          return [x.ehr, body.context.start_time.value, s, d] as [string, string, number, number];
        })
        .sort((a, b) => b[1].localeCompare(a[1])),
      total_count: vitalComps.length,
      execution_time_ms: timing(57),
    },
  },
  {
    name: "Compositions per template",
    query: `SELECT c/archetype_details/template_id/value AS template, COUNT(c) AS compositions
FROM EHR e
CONTAINS COMPOSITION c`,
    result: {
      columns: [
        { name: "template", path: "c/archetype_details/template_id/value" },
        { name: "compositions", path: null },
      ],
      rows: DEMO_TEMPLATES.map((t) => [
        t.template_id,
        ALL_COMPS.filter((x) => x.c.template_id === t.template_id).length,
      ]),
      total_count: DEMO_TEMPLATES.length,
      execution_time_ms: timing(31),
    },
  },
  {
    name: "EHRs and subjects",
    query: `SELECT e/ehr_id/value AS ehr, e/ehr_status/subject/external_ref/id/value AS subject
FROM EHR e`,
    result: {
      columns: [
        { name: "ehr", path: "e/ehr_id/value" },
        { name: "subject", path: "e/ehr_status/subject/external_ref/id/value" },
      ],
      rows: DEMO_EHRS.map((e) => [e.ehr_id, e.subject_id]),
      total_count: DEMO_EHRS.length,
      execution_time_ms: timing(18),
    },
  },
];

export const DEMO_SAVED_QUERIES: SavedQuery[] = DEMO_AQL_EXAMPLES.map((q, i) => ({
  id: `demo-query-${i + 1}`,
  name: q.name,
  query: q.query,
  server_id: DEMO_SERVER_ID,
  created_at: "2026-10-01T09:00:00Z",
}));
