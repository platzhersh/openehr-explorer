<script setup lang="ts">
import { ref, shallowRef, watch, computed, nextTick, onMounted, onBeforeUnmount } from "vue";
import { useRoute, useRouter } from "vue-router";
import { useServerStore } from "../stores/server";
import { apiRoot } from "../lib/apiPath";
import { useEhrStore } from "../stores/ehr";
import { useTemplateStore } from "../stores/template";
import { useCompositionStore } from "../stores/composition";
import { useAnalytics } from "../composables/useAnalytics";
import { invoke } from "@tauri-apps/api/core";
import EhrCreateDialog from "../components/EhrCreateDialog.vue";
import JsonViewer from "../components/JsonViewer.vue";
import ConfirmDialog from "../components/ConfirmDialog.vue";
import PlusIcon from "../components/PlusIcon.vue";
import SearchableSelect, { type SearchableSelectOption } from "../components/SearchableSelect.vue";
import { normalizeWebTemplate } from "../lib/webtemplate";
import { exportMbForm, keepRecordedContext, peekMbForm, MbFormError } from "../lib/mbForm";
import * as drafts from "../lib/compositionDraft";
import { adaptForMedblocks, fromFormKey, toFormData } from "../lib/mbTemplate";
import { cycleBoolean } from "../lib/mbCheckbox";
import { precedingVersionUid } from "../lib/versionUid";
import { languageOptions } from "../lib/languageOptions";
import CompositionValidationResult from "../components/CompositionValidationResult.vue";
import {
  supportsCompositionValidation,
  type CompositionValidation,
} from "../lib/compositionValidation";

const analytics = useAnalytics();

const props = defineProps<{
  templateId?: string;
  ehrId?: string;
  compositionUid?: string;
}>();

const route = useRoute();
const router = useRouter();
const serverStore = useServerStore();
const ehrStore = useEhrStore();
const templateStore = useTemplateStore();
const compositionStore = useCompositionStore();

// True when the route is editing an existing composition
// (/edit/:ehrId/:compositionUid) rather than creating one from a template.
// A single boolean check here (vs. repeating `props.compositionUid &&
// props.ehrId` at each call site) also keeps onMounted's branching — and so
// its cognitive complexity — down.
const isEditRoute = computed(() => !!(props.compositionUid && props.ehrId));

const selectedEhrId = ref("");
const composerName = ref("");
const language = ref("en");
const territory = ref("US");
const compositionTime = ref("");
const showEhrDialog = ref(false);
const showPreview = ref(false);
const isEditMode = ref(false);
// True whenever loadCompositionForEdit hasn't (yet, or successfully) loaded
// the composition being edited — gates the Update button so a load failure
// can't silently submit a blank/partial form over the real composition (see
// loadCompositionForEdit).
const editLoadFailed = ref(false);
// medblocks-ui logs and swallows its own generation errors, leaving no fields.
const formGenerationFailed = ref(false);
const loading = ref(false);
const error = ref<string | null>(null);
// Errors from the last Create/Update, shown next to that button.
const submitError = ref<string | null>(null);
const success = ref<string | null>(null);
const flatData = ref<Record<string, unknown>>({});
// The Request/Response debug panel shows a plain-text summary line (method
// + URL, or HTTP status) alongside the actual JSON payload, rendered with
// JsonViewer — see ADR-0021. `*Payload` is null until there's something to
// show (or when the response was a bare error string with no JSON body).
const requestSummaryLine = ref<string>("");
const requestPayload = ref<unknown>(null);
const responseSummaryLine = ref<string>("");
const responsePayload = ref<unknown>(null);
// Template ID for edit mode is resolved from the existing composition since
// the /edit/:ehrId/:compositionUid route carries no templateId param.
const resolvedTemplateId = ref<string>("");
// Snapshot of the composition as originally loaded for editing, captured
// once by loadCompositionForEdit. `composerName`/`language`/`territory`/
// `flatData` above track live (possibly user-edited) form state, so Reset
// needs this separate copy to revert to the last-saved composition instead
// of wiping the form blank (see handleReset).
const originalEditState = ref<{
  composerName: string;
  language: string;
  territory: string;
  flatData: Record<string, unknown>;
  compositionTime: string;
} | null>(null);

const languages = computed(() =>
  languageOptions(
    (templateStore.selectedWebTemplate?.languages as string[] | undefined) ?? [],
    language.value,
    originalEditState.value?.language,
  ),
);

const feedbackRef = ref<HTMLElement | null>(null);

// Results render at the end of the form, which may be far from the action bar.
async function revealFeedback() {
  await nextTick();
  feedbackRef.value?.scrollIntoView({ block: "nearest" });
}

// medblocks-ui comes from a CDN (ADR-0008); without it <mb-auto-form> stays empty.
const formLibraryMissing = !window.customElements?.get("mb-auto-form");
function reloadApp() {
  window.location.reload();
}

// Draft state: nothing is saved until the form is built and any old draft is
// back in it, so an empty form can never overwrite a draft.
let draftsActive = false;
let draftStorageKey = "";
let blankForm = "";
let draftTimer: ReturnType<typeof setTimeout> | undefined;
const draftRestored = ref(false);
const timeEdited = ref(false);
const showResetConfirm = ref(false);
// The fields as last read for the FLAT preview: the form element isn't reactive,
// so this is re-read after every edit.
const previewFields = shallowRef<Record<string, unknown> | null>(null);
function refreshPreview() {
  previewFields.value = mbFormRef.value ? peekForm(compositionIsoTime()) : null;
}

// medblocks-ui form ref
const mbFormRef = ref<HTMLElement | null>(null);

const isReady = computed(() => {
  // Form can be shown if template is loaded - EHR selection is only required for submission
  return !formLibraryMissing && templateStore.selectedWebTemplate && serverStore.activeServerId;
});

// Sorted EHRs (newest first, matching EHR Browser order)
const sortedEhrs = computed(() => {
  return [...ehrStore.ehrs].sort((a, b) => {
    const timeA = a.time_created ? new Date(a.time_created).getTime() : 0;
    const timeB = b.time_created ? new Date(b.time_created).getTime() : 0;
    return timeB - timeA; // Descending order (newest first)
  });
});

// One option per EHR, labeled by its full ehr_id (searchable in full, not
// just an 8-char prefix) plus the subject_id when the server reports one.
const ehrOptions = computed<SearchableSelectOption[]>(() =>
  sortedEhrs.value.map((ehr) => {
    const subjectSuffix = ehr.subject_id ? ` (${ehr.subject_id})` : "";
    return { value: ehr.ehr_id, label: `${ehr.ehr_id}${subjectSuffix}` };
  }),
);

// The following onMounted helpers are split out purely to keep its cognitive
// complexity manageable — each is an independent concern (resolving edit
// mode's implicit template ID, loading the web template) rather than a step
// in a shared decision tree.

// Edit mode: the route carries no templateId, so resolve it from the
// existing composition's archetype details before loading the template.
// Also returns the fetched (structured) composition, since
// loadCompositionForEdit needs it too, for composer/language/territory (see
// there for why), and shouldn't re-fetch what's already in hand.
async function resolveEditTemplateId(
  ehrId: string,
  compositionUid: string,
): Promise<{ templateId: string; existingComposition: Record<string, unknown> | null }> {
  try {
    const existingComposition = await invoke<Record<string, unknown>>("get_composition", {
      serverId: serverStore.activeServerId,
      ehrId,
      compositionUid,
    });
    const templateId =
      ((existingComposition as any)?.archetype_details?.template_id?.value as string) ||
      ((existingComposition as any)?.archetype_node_id as string) ||
      "";
    return { templateId, existingComposition };
  } catch (e) {
    console.error("Failed to resolve template ID from composition:", e);
    return { templateId: "", existingComposition: null };
  }
}

async function loadWebTemplateOrSetError(templateId: string) {
  if (!templateId) {
    error.value = "No template ID provided";
    return;
  }
  try {
    await templateStore.fetchWebTemplate(serverStore.activeServerId as string, templateId);
  } catch (e) {
    console.error("Failed to fetch web template:", e);
    error.value = `Failed to load template: ${e}`;
  }
}

// Initialize
onMounted(async () => {
  if (!serverStore.activeServerId) {
    error.value = "No server selected";
    return;
  }

  // Enter edit mode — and block submission — synchronously, before any
  // await below. Without this, a stale selectedWebTemplate from a
  // previously-mounted create/edit route can keep the form (and an
  // enabled Submit button, since composerName may already carry a leftover
  // value) visible while this composition's own data is still loading,
  // letting a click fall through to the create path instead of updating
  // the requested composition.
  if (isEditRoute.value) {
    isEditMode.value = true;
    editLoadFailed.value = true;
  }

  // Fetch EHRs for selector
  await ehrStore.fetchEhrs(serverStore.activeServerId, 0);

  // Pre-select EHR if provided
  if (props.ehrId) {
    selectedEhrId.value = props.ehrId;
  }

  // Load template
  let templateId = props.templateId || (route.params.templateId as string);
  let existingComposition: Record<string, unknown> | null = null;
  if (!templateId && isEditRoute.value) {
    ({ templateId, existingComposition } = await resolveEditTemplateId(
      props.ehrId as string,
      props.compositionUid as string,
    ));
  }
  resolvedTemplateId.value = templateId || "";

  await loadWebTemplateOrSetError(templateId);

  // Edit mode: load existing composition (isEditMode/editLoadFailed were
  // already set synchronously above).
  if (isEditRoute.value) {
    await loadCompositionForEdit(existingComposition);
  }

  // Set default time — edit mode already restored the composition's own
  // context/start_time above; only a genuinely new composition wants "now".
  if (!isEditMode.value) {
    compositionTime.value = currentMinute();
  }

  // Push the web template — and, in edit mode, the composition's existing
  // FLAT data — into the mb-auto-form element once it has mounted.
  if (!formLibraryMissing) void hydrateMbForm();
});

// The version the edit is based on, sent as If-Match.
const editedVersionUid = ref("");

async function loadCompositionForEdit(existingComposition: Record<string, unknown> | null) {
  if (!props.ehrId || !props.compositionUid || !serverStore.activeServerId) return;

  // Assumed failed until the load below fully succeeds — a thrown error or
  // an empty FLAT response both leave this set, so a failed load can't
  // silently let the user submit a blank/partial form over the real
  // composition (see the Update button's :disabled binding).
  editLoadFailed.value = true;

  try {
    loading.value = true;

    // composer/language/territory are RM attributes on the composition
    // itself, not archetype content — EHRbase's FLAT representation (fetched
    // below) omits them entirely, so they have to come from the structured
    // composition instead. Reuse the one already fetched for template-ID
    // resolution when we have it; otherwise fetch it fresh.
    const composition =
      existingComposition ??
      (await invoke<Record<string, unknown>>("get_composition", {
        serverId: serverStore.activeServerId,
        ehrId: props.ehrId,
        compositionUid: props.compositionUid,
      }));
    editedVersionUid.value = precedingVersionUid(props.compositionUid, composition);
    composerName.value = ((composition as any)?.composer?.name as string) || "";
    language.value = ((composition as any)?.language?.code_string as string) || "en";
    territory.value = ((composition as any)?.territory?.code_string as string) || "US";
    // context/start_time is another RM attribute the FLAT representation
    // omits — read it from the structured composition too. This also feeds
    // any archetype paths the web template defaults from ctx/time (e.g. a
    // HISTORY's origin): leaving compositionTime at its "now" default on
    // edit would resubmit those paths as freshly "now" while paths carried
    // through unchanged from the imported FLAT data (like an already-set
    // history origin) stay at their original, much older time — a mismatch
    // servers reject (e.g. EHRBase/FerroEHR's HISTORY.Events_valid check).
    const startTime = (composition as any)?.context?.start_time?.value as string | undefined;
    if (startTime) {
      compositionTime.value = toDatetimeLocalValue(new Date(startTime));
    }

    const flatComp = await invoke<Record<string, unknown> | null>("get_composition_flat", {
      serverId: serverStore.activeServerId,
      ehrId: props.ehrId,
      compositionUid: props.compositionUid,
    });

    if (!flatComp || Object.keys(flatComp).length === 0) {
      error.value = "Composition returned no FLAT data";
      return;
    }
    // hydrateMbForm() pushes this into the mb-auto-form once it has mounted
    // — after its webTemplate, so it knows what to do with these paths.
    flatData.value = flatComp;
    originalEditState.value = {
      composerName: composerName.value,
      language: language.value,
      territory: territory.value,
      flatData: flatComp,
      compositionTime: compositionTime.value,
    };
    editLoadFailed.value = false;
  } catch (e) {
    error.value = `Could not load composition in FLAT format: ${e}`;
  } finally {
    loading.value = false;
  }
}

// Pushes the web template — and, in edit mode, the composition's existing
// FLAT data (via `flatData`, set by loadCompositionForEdit) — into the
// mb-auto-form element.
//
// mb-auto-form (medblocks-ui) has no settable `value`/`data` property —
// only `templateId`, `ctx`, `config`, `webTemplate`, `variant`, and
// `addContext` are reactive properties. Pre-population instead goes through
// its `import(composition)` method, which rebuilds its internal form DOM
// (including repeatable groups) from `webTemplate` before binding values
// into it. That DOM rebuild happens on a Lit update cycle triggered by
// setting `.webTemplate`, so `import()` has to wait for `updateComplete`
// or it binds against a form that isn't there yet.
//
// Retries briefly since the element itself only mounts once `isReady` has
// flowed through a render pass.
async function hydrateMbForm(attempt = 0) {
  if (!mbFormRef.value || !templateStore.selectedWebTemplate) {
    if (attempt >= 20) {
      console.warn("mb-auto-form did not mount in time; could not initialize the form");
      // Don't leave an Example-tab hand-off for this template to fill a later form.
      const abandoned =
        resolvedTemplateId.value || props.templateId || (route.params.templateId as string);
      if (templateStore.pendingExample?.templateId === abandoned) {
        templateStore.pendingExample = null;
      }
      return;
    }
    setTimeout(() => void hydrateMbForm(attempt + 1), 100);
    return;
  }

  const formEl = mbFormRef.value as any;
  const normalized = normalizeWebTemplate(templateStore.selectedWebTemplate);
  formGenerationFailed.value = false;
  formEl.webTemplate = adaptForMedblocks(normalized);
  console.log("Web Template loaded (normalized):", normalized);
  await formEl.updateComplete;
  await settle();
  if (hasNoFields(formEl)) {
    formGenerationFailed.value = true;
    templateStore.pendingExample = null;
    return;
  }

  if (isEditMode.value && Object.keys(flatData.value).length > 0) {
    if (typeof formEl.import === "function") {
      importIntoForm(formEl, flatData.value);
    } else {
      console.warn("mb-auto-form has no import() method; could not pre-populate composition data");
    }
  }
  await formEl.updateComplete;
  await settle();
  blankForm = formSnapshot();
  const prefilled = await loadExample(formEl);
  if (!isEditMode.value) await startDrafts(formEl, prefilled);
  refreshPreview();
}

function hasNoFields(formEl: any): boolean {
  const container = formEl.shadowRoot?.querySelector("#autoForm");
  return container?.childElementCount === 0;
}

// import() and clear() rebuild the fields after a short delay.
function settle() {
  return new Promise((resolve) => setTimeout(resolve, 50));
}

// The fields as they stand, with a fixed context time so they compare equal
// until the user changes something.
function formData(): Record<string, unknown> | null {
  return peekForm("1970-01-01T00:00:00.000Z");
}

function formSnapshot(): string {
  return JSON.stringify(formData());
}

// Restores the draft for this form (unless it was just filled from an example),
// then starts saving. Edit mode never uses drafts: one would replace the
// composition's own data.
async function startDrafts(formEl: any, prefilled: boolean) {
  draftStorageKey = drafts.draftKey(
    serverStore.activeServerId as string,
    resolvedTemplateId.value,
    props.ehrId,
  );
  const draft = prefilled ? null : drafts.loadDraft(draftStorageKey);
  if (draft) {
    selectedEhrId.value = props.ehrId || draft.ehrId;
    composerName.value = draft.composerName;
    language.value = draft.language;
    territory.value = draft.territory;
    if (draft.time) {
      compositionTime.value = draft.time;
      timeEdited.value = true;
    }
    importIntoForm(formEl, draft.form);
    await settle();
    draftRestored.value = true;
  }
  draftsActive = true;
}

function hasUnsavedInput(): boolean {
  const original = originalEditState.value;
  return (
    composerName.value !== (original?.composerName ?? "") ||
    language.value !== (original?.language ?? "en") ||
    territory.value !== (original?.territory ?? "US") ||
    timeEdited.value ||
    formSnapshot() !== blankForm
  );
}

function saveDraft() {
  clearTimeout(draftTimer);
  const form = formData();
  // Without the fields there is nothing to compare or keep: leave the draft be.
  if (!draftsActive || !form) return;
  if (!hasUnsavedInput()) {
    drafts.clearDraft(draftStorageKey);
    return;
  }
  drafts.saveDraft(draftStorageKey, {
    ehrId: selectedEhrId.value,
    composerName: composerName.value,
    language: language.value,
    territory: territory.value,
    time: timeEdited.value ? compositionTime.value : "",
    form,
  });
}

function stopDrafts() {
  clearTimeout(draftTimer);
  draftsActive = false;
}

function handleFormEdited() {
  clearValidation();
  scheduleSync();
}

// Refreshes the preview and draft, after the field that fired the event has
// taken its new value. Also run on clicks (adding or removing a section), which
// alone don't make a validation result stale.
function scheduleSync() {
  clearTimeout(draftTimer);
  draftTimer = setTimeout(() => {
    refreshPreview();
    saveDraft();
  }, 200);
}

// import() for FLAT data as servers spell it.
function importIntoForm(formEl: any, flat: Record<string, unknown>) {
  const webTemplate = templateStore.selectedWebTemplate;
  formEl?.import?.(webTemplate ? toFormData(flat, normalizeWebTemplate(webTemplate)) : flat);
}

// Pre-fills the form from the Template Browser's Example tab when it opened this
// form; otherwise fetches the default example (only logged, for debugging).
async function loadExample(formEl: any) {
  const templateId =
    resolvedTemplateId.value || props.templateId || (route.params.templateId as string);

  const pending = templateStore.pendingExample;
  templateStore.pendingExample = null;
  if (
    pending &&
    !isEditMode.value &&
    pending.templateId === templateId &&
    pending.serverId === serverStore.activeServerId
  ) {
    await prefillFromExample(formEl, pending.flat);
    await settle();
    return true;
  }

  // Fetch example FLAT composition from EHRBase (source of truth per Medium article)
  if (templateId && serverStore.activeServerId) {
    try {
      const example = await invoke("get_template_example", {
        serverId: serverStore.activeServerId,
        templateId,
      });
      console.log("EHRBase FLAT example (source of truth):", example);
    } catch (e) {
      console.warn("Could not fetch template example:", e);
    }
  }
  return false;
}

// FLAT keys the form manages itself (ctx/* shortcuts, set from its own fields).
function exampleFormData(flat: Record<string, unknown>): Record<string, unknown> {
  return Object.fromEntries(Object.entries(flat).filter(([key]) => !key.startsWith("ctx/")));
}

async function prefillFromExample(formEl: any, flat: Record<string, unknown>) {
  const data = exampleFormData(flat);
  flatData.value = data;
  if (typeof formEl.updateComplete?.then === "function") await formEl.updateComplete;
  if (typeof formEl.import === "function") {
    importIntoForm(formEl, data);
  } else {
    console.warn("mb-auto-form has no import() method; could not pre-fill the example");
  }
}

// Why Create/Update is disabled, in words.
const missingToSubmit = computed(() => {
  const missing = [
    !selectedEhrId.value && "select an EHR",
    !composerName.value.trim() && "enter a composer name",
  ].filter(Boolean);
  if (!missing.length) return "";
  const action = isEditMode.value ? "update" : "create";
  return `To ${action} this composition, ${missing.join(" and ")}.`;
});

// Validate without saving (offered only where the server supports it).
const canValidate = computed(() =>
  supportsCompositionValidation(serverStore.activeServer?.server_type),
);
const validating = ref(false);
const validationResult = ref<CompositionValidation | null>(null);
const validationFailure = ref<string | null>(null);
// Bumped whenever what was validated may no longer be what's on screen, so a
// reply that arrives after an edit is dropped instead of shown as current.
let validationRun = 0;

function clearValidation() {
  validationRun++;
  validating.value = false;
  validationResult.value = null;
  validationFailure.value = null;
}

watch(
  [
    composerName,
    language,
    territory,
    compositionTime,
    resolvedTemplateId,
    () => route.params.templateId,
    () => serverStore.activeServerId,
  ],
  clearValidation,
);

async function handleValidate() {
  clearValidation();
  const run = validationRun;
  validating.value = true;
  try {
    const result = await compositionStore.validateComposition(
      serverStore.activeServerId as string,
      resolveSubmitTemplateId(),
      buildSubmitPayload(),
    );
    void analytics.track("composition_validated", { outcome: result.valid ? "valid" : "invalid" });
    if (run === validationRun) validationResult.value = result;
  } catch (e) {
    void analytics.track("composition_validated", { outcome: "error" });
    if (run === validationRun) {
      validationFailure.value = e instanceof MbFormError ? e.message : String(e);
    }
  } finally {
    if (run === validationRun) {
      validating.value = false;
      void revealFeedback();
    }
  }
}

function handleMbSubmit(event: Event) {
  const customEvent = event as CustomEvent;
  flatData.value = customEvent.detail || {};
}

function buildFlatPayload(): Record<string, unknown> {
  const payload = { ...flatData.value };

  // Add context fields
  payload["ctx/language"] = language.value;
  payload["ctx/territory"] = territory.value;
  payload["ctx/composer_name"] = composerName.value;
  payload["ctx/time"] = compositionTime.value || new Date().toISOString();

  return payload;
}

// A medblocks-ui field we skip when transforming its export() output —
// either owned by the ctx/* shortcuts we add ourselves, or metadata rather
// than actual composition content.
function shouldSkipMedblocksField(key: string): boolean {
  if (key.startsWith("ctx/")) return true;
  // Context-related fields medblocks exports alongside ctx/* (e.g.
  // "minimal/language|code" or "minimal/minimal:0/language|code")
  if (/\/(language|territory|composer|encoding)\|/.exec(key)) return true;
  // Name fields are metadata, not actual content — FLAT format omits them
  if (key.endsWith("/name")) return true;
  // Structural metadata at the event_series level
  if (/event_series\/(duration|period)$/.exec(key)) return true;
  return false;
}

// Rewrites one medblocks-ui export() path into EHRBase FLAT format, per the
// oehrpy validator's expectations: "arbol/text/value" -> "arbol/name|value",
// and a trailing /attribute -> |attribute for known data-value attributes
// only (not structural paths like /time in the middle).
function transformMedblocksKey(key: string): string {
  const transformedKey = fromFormKey(key).replace(/\/text\/value$/, "/name|value");

  const lastSlashIndex = transformedKey.lastIndexOf("/");
  if (lastSlashIndex === -1) return transformedKey;

  const lastSegment = transformedKey.substring(lastSlashIndex + 1);
  const pipeAttributes = ["value", "magnitude", "unit", "code", "terminology"];
  if (!pipeAttributes.includes(lastSegment)) return transformedKey;

  return transformedKey.substring(0, lastSlashIndex) + "|" + lastSegment;
}

// Transforms a raw medblocks-ui export() object into an EHRBase-compatible
// FLAT payload (minus context fields — see withContextFields). Shared by
// the live preview and the actual submit path so they can't drift apart.
function transformMedblocksExport(rawData: Record<string, unknown>): Record<string, unknown> {
  const formData: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(rawData)) {
    if (shouldSkipMedblocksField(key)) continue;
    formData[transformMedblocksKey(key)] = value;
  }
  return formData;
}

// The instant in the Time field.
function compositionIsoTime(): string {
  return compositionTime.value
    ? new Date(compositionTime.value).toISOString()
    : new Date().toISOString();
}

// The form's data as a FLAT payload, without the ctx/* shortcuts.
function readMbForm(isoTime: string): Record<string, unknown> {
  let data = exportMbForm(mbFormRef.value, { time: isoTime });
  if (isEditMode.value && originalEditState.value) {
    data = keepRecordedContext(mbFormRef.value, data, originalEditState.value.flatData);
  }
  return transformMedblocksExport(data);
}

// Like readMbForm, but without validating (see peekMbForm).
function peekForm(isoTime: string): Record<string, unknown> | null {
  let data = peekMbForm(mbFormRef.value, { time: isoTime });
  if (data && isEditMode.value && originalEditState.value) {
    data = keepRecordedContext(mbFormRef.value, data, originalEditState.value.flatData);
  }
  return data && transformMedblocksExport(data);
}

// "Now" without seconds, so the Time field shows none.
function currentMinute(): string {
  return `${toDatetimeLocalValue(new Date()).slice(0, 16)}:00.000`;
}

// Seconds and milliseconds are shown only when the value has them (a saved
// composition's start time keeps its exact instant).
const timeStep = computed(() =>
  /T\d\d:\d\d(:00(\.000)?)?$/.test(compositionTime.value) ? 60 : 0.001,
);

// Converts an absolute instant to the value format <input type="datetime-local">
// expects: a timezone-naive "YYYY-MM-DDTHH:mm:ss.sss" string read as the
// *local* timezone (the input's step="0.001" — see the template — is what
// makes it accept and display milliseconds instead of truncating to the
// minute). date.toISOString() returns UTC, so slicing that directly (as this
// code used to) silently reinterprets a UTC wall-clock time as local — only
// correct for UTC browsers, off by the local offset everywhere else, which
// then compounds when the field round-trips back through `new Date(value)`
// on submit. Keeping milliseconds matters here too: truncating them means an
// unchanged edit-time restore still submits a different instant than the
// composition's original one.
function toDatetimeLocalValue(date: Date): string {
  const localMs = date.getTime() - date.getTimezoneOffset() * 60000;
  return new Date(localMs).toISOString().slice(0, 23);
}

// Merges the ctx/* shortcuts (which EHRBase expands automatically) onto a
// transformed FLAT payload.
function withContextFields(
  formData: Record<string, unknown>,
  isoTime: string,
): Record<string, unknown> {
  return {
    ...formData,
    "ctx/language": language.value,
    "ctx/territory": territory.value,
    "ctx/composer_name": composerName.value,
    "ctx/time": isoTime,
  };
}

// Mirrors flat_composition_content_type() in src-tauri/src/commands/composition.rs —
// keep the two in sync. FerroEHR only accepts the openEHR REST spec's
// current FLAT media type (application/openehr.wt.flat+json, per its own
// 415 error message); EHRBase's actual deployed endpoint only recognizes
// the older application/openehr.wt.flat.schema+json variant. Better
// Platform / generic servers keep the `.schema` value this app has always
// sent them.
function flatCompositionContentType(): string {
  return serverStore.activeServer?.server_type === "ferro_ehr"
    ? "application/openehr.wt.flat+json"
    : "application/openehr.wt.flat.schema+json";
}

const previewData = computed<unknown>(() =>
  previewFields.value
    ? withContextFields(previewFields.value, compositionIsoTime())
    : buildFlatPayload(),
);

// The following handleSubmit helpers are split out of it purely to keep its
// cognitive complexity manageable — each one is an independent concern
// (validation, form export, template resolution, request-URL construction,
// the actual store call) rather than a step in a shared decision tree, so
// pulling them out doesn't change behavior, only where each branch lives.

// Returns a user-facing validation error, or null when it's fine to submit.
function validateSubmission(): string | null {
  if (!selectedEhrId.value || !serverStore.activeServerId) {
    console.error("Validation failed: no EHR or server selected");
    return "Please select an EHR";
  }
  if (!composerName.value) {
    console.error("Validation failed: no composer name");
    return "Please enter a composer name";
  }
  // Defense in depth alongside the Submit button's :disabled binding: reject
  // an edit submission outright while the composition's own data is still
  // loading (or failed to load), so a click during that window can never
  // fall through to the create path or overwrite the composition with
  // incomplete form data.
  if (formGenerationFailed.value) {
    return "The form for this template could not be generated, so nothing was sent";
  }
  if (isEditMode.value && editLoadFailed.value) {
    return "Could not load the composition to edit — reload the page to try again";
  }
  return null;
}

// Reads the mb-auto-form's current data via its export() method. medblocks-ui
// paths follow the pattern "template_short/archetype:0/path/to/field" and
// need transforming to EHRBase FLAT format — see transformMedblocksExport.
function exportFormData(isoTime: string): Record<string, unknown> {
  if (!mbFormRef.value) {
    console.error("mbFormRef is null");
    throw new Error("Form reference not available");
  }
  try {
    const formData = readMbForm(isoTime);
    console.log("Form data:", formData);
    return formData;
  } catch (e) {
    console.error("Failed to export form data:", e);
    if (e instanceof MbFormError) throw e;
    throw new Error(`Form export failed: ${e}`);
  }
}

function resolveSubmitTemplateId(): string {
  const templateId =
    resolvedTemplateId.value || props.templateId || (route.params.templateId as string);
  if (!templateId) {
    throw new Error("Template ID not found");
  }
  return templateId;
}

// Mirrors what the Rust command actually sends, for the request-details
// display. The PUT path takes only the bare VERSIONED_OBJECT uid — EHRBase
// 404s ("only UUID-type versionedObjectUids are supported") if the
// ::system::version suffix is left on; that full string belongs in If-Match
// instead. Mirrors update_composition's versioned_object_uid.
// Full API root (base URL + prefix), same as the backend's `api_root()`.
function activeApiRoot(): string {
  const server = serverStore.activeServer;
  return server ? apiRoot(server.base_url, server.api_path_prefix) : "";
}

function buildRequestUrl(templateId: string): { method: string; url: string } {
  if (isEditMode.value) {
    return {
      method: "PUT",
      url: `${activeApiRoot()}/ehr/${selectedEhrId.value}/composition/${props.compositionUid?.split("::")[0]}`,
    };
  }
  return {
    method: "POST",
    url: `${activeApiRoot()}/ehr/${selectedEhrId.value}/composition?templateId=${encodeURIComponent(templateId)}`,
  };
}

// Submits the payload via the appropriate store action and records the
// resulting success message/analytics event.
async function submitCompositionPayload(
  templateId: string,
  payload: Record<string, unknown>,
): Promise<string> {
  const serverId = serverStore.activeServerId as string;
  if (isEditMode.value && props.compositionUid) {
    console.log("Update mode");
    const result = await compositionStore.updateComposition(
      serverId,
      selectedEhrId.value,
      editedVersionUid.value,
      templateId,
      payload,
    );
    success.value = `Composition updated successfully! New version: ${result}`;
    console.log("Update successful:", result);
    void analytics.track("composition_edited", { outcome: "success" });
    return result;
  }

  console.log("Create mode");
  const result = await compositionStore.createComposition(
    serverId,
    selectedEhrId.value,
    templateId,
    payload,
  );
  success.value = `Composition created successfully! UID: ${result}`;
  console.log("Create successful:", result);
  void analytics.track("composition_created", { outcome: "success" });
  return result;
}

// The FLAT payload for the form as it stands. Shared by validate and submit, so
// what is validated is what would be saved.
function buildSubmitPayload(): Record<string, unknown> {
  const isoTime = compositionIsoTime();
  // Build payload following EHRBase 2.x actual format
  return withContextFields(exportFormData(isoTime), isoTime);
}

async function handleSubmit() {
  console.log("handleSubmit called");

  const validationError = validateSubmission();
  if (validationError) {
    submitError.value = validationError;
    return;
  }

  submitError.value = null;
  success.value = null;
  clearValidation();
  loading.value = true;

  try {
    const payload = buildSubmitPayload();
    const templateId = resolveSubmitTemplateId();

    console.log("Final payload:", payload);
    console.log("Template ID:", templateId);

    // Build request details
    const { method, url } = buildRequestUrl(templateId);
    const ifMatchLine = isEditMode.value ? `\nIf-Match: "${editedVersionUid.value}"` : "";
    requestSummaryLine.value = `${method} ${url}\nContent-Type: ${flatCompositionContentType()}\nopenehr-template-id: ${templateId}${ifMatchLine}`;
    requestPayload.value = payload;

    console.log("Submitting composition...");

    const result = await submitCompositionPayload(templateId, payload);

    // The exact status code varies by server (EHRBase/FerroEHR return
    // 200 or 204 for updates, 201 for creates), and the Tauri command only
    // surfaces the resulting uid, not the status line — so this reports the
    // outcome, not a literal status code.
    responseSummaryLine.value = isEditMode.value ? "Composition updated (2xx)" : "HTTP 201 Created";
    responsePayload.value = { uid: { value: result } };

    stopDrafts();
    drafts.clearDraft(draftStorageKey);
    draftRestored.value = false;

    // Navigate to composition view after short delay
    setTimeout(() => {
      router.push({
        name: "composition",
        params: { ehrId: selectedEhrId.value, compositionUid: result },
      });
    }, 2000);
  } catch (e) {
    console.error("Composition submission error:", e);
    void analytics.track(isEditMode.value ? "composition_edited" : "composition_created", {
      outcome: "error",
    });
    // A form problem is shown next to the button that was clicked, and no
    // request was made, so there is no response to report.
    if (e instanceof MbFormError) {
      validationFailure.value = e.message;
      return;
    }
    submitError.value = String(e);
    responseSummaryLine.value = `Error: ${e}`;
    responsePayload.value = null;
  } finally {
    loading.value = false;
    console.log("handleSubmit completed");
    await revealFeedback();
  }
}

function requestReset() {
  if (hasUnsavedInput()) showResetConfirm.value = true;
}

async function handleReset() {
  showResetConfirm.value = false;
  clearValidation();
  // Editing an existing composition: revert to the composition as loaded,
  // not a blank form — the user is undoing their in-progress edits, not
  // starting a new composition.
  if (isEditMode.value && originalEditState.value) {
    const original = originalEditState.value;
    composerName.value = original.composerName;
    language.value = original.language;
    territory.value = original.territory;
    flatData.value = original.flatData;
    compositionTime.value = original.compositionTime;
    // mb-auto-form has no reset()/value setter — import() is how its data
    // is (re-)populated (see hydrateMbForm for why .value isn't real here).
    importIntoForm(mbFormRef.value, original.flatData);
  } else {
    // New composition: clear() is mb-auto-form's equivalent of reset().
    (mbFormRef.value as any)?.clear?.();
    composerName.value = "";
    language.value = "en";
    territory.value = "US";
    flatData.value = {};
    compositionTime.value = currentMinute();
    drafts.clearDraft(draftStorageKey);
  }
  timeEdited.value = false;
  draftRestored.value = false;
  error.value = null;
  submitError.value = null;
  success.value = null;
  await settle();
  refreshPreview();
}

function handleEhrCreated(newEhrId: string) {
  showEhrDialog.value = false;
  selectedEhrId.value = newEhrId;
  // Refresh EHR list
  if (serverStore.activeServerId) {
    ehrStore.fetchEhrs(serverStore.activeServerId, 0);
  }
}

watch([selectedEhrId, composerName, language, territory, compositionTime], scheduleSync);

onBeforeUnmount(saveDraft);

// Watch for template changes and reset form state
watch(
  () => route.params.templateId,
  async (newTemplateId, oldTemplateId) => {
    if (newTemplateId && newTemplateId !== oldTemplateId) {
      console.log(`Template changed from ${oldTemplateId} to ${newTemplateId}, resetting form`);

      // The old template's fields are still on screen: keep them, then stop
      // saving until the new form is built.
      saveDraft();
      stopDrafts();
      draftRestored.value = false;
      timeEdited.value = false;

      // Validate and submit must name the template whose fields are on screen.
      resolvedTemplateId.value = newTemplateId as string;

      // Reset form state
      flatData.value = {};
      error.value = null;
      submitError.value = null;
      success.value = null;
      compositionTime.value = currentMinute();

      // Reset medblocks form (mb-auto-form's method is clear(), not reset())
      if (mbFormRef.value) {
        (mbFormRef.value as any).clear?.();
      }

      // Load new template
      if (serverStore.activeServerId) {
        try {
          await templateStore.fetchWebTemplate(serverStore.activeServerId, newTemplateId as string);

          if (!formLibraryMissing) void hydrateMbForm();
        } catch (e) {
          console.error("Failed to fetch web template:", e);
          error.value = `Failed to load template: ${e}`;
        }
      }
    }
  },
);
</script>

<template>
  <div class="composition-form">
    <div class="form-column">
      <div class="form-container">
        <div class="form-header">
          <h1>{{ isEditMode ? "Edit" : "New" }} Composition</h1>
          <div class="header-actions">
            <button class="btn btn-sm" @click="showPreview = !showPreview">
              {{ showPreview ? "Hide" : "Show" }} FLAT Preview
            </button>
            <button class="btn btn-sm" @click="requestReset">Reset</button>
          </div>
        </div>

        <div v-if="error" class="error-banner">{{ error }}</div>
        <output v-if="draftRestored" class="draft-notice">
          Restored your unsaved draft.
          <button type="button" class="btn btn-sm" @click="requestReset">Discard draft</button>
        </output>

        <!-- EHR Selector -->
        <div class="form-section">
          <h3>EHR</h3>
          <div class="ehr-selector">
            <SearchableSelect
              class="ehr-select"
              aria-label="Select EHR"
              :options="ehrOptions"
              :model-value="selectedEhrId || null"
              :disabled="isEditMode"
              placeholder="Select an EHR"
              search-placeholder="Search EHRs..."
              @update:model-value="(id) => (selectedEhrId = id ?? '')"
            />
            <button v-if="!isEditMode" class="btn" @click="showEhrDialog = true">
              <PlusIcon />
              Create New EHR
            </button>
          </div>
        </div>

        <!-- Context Fields -->
        <div class="form-section">
          <h3>Context</h3>
          <div class="context-grid">
            <div class="form-field">
              <label>Composer Name *</label>
              <input
                v-model="composerName"
                type="text"
                class="input"
                placeholder="e.g., Dr. Smith"
                required
              />
            </div>
            <div class="form-field">
              <label>Language</label>
              <select v-model="language" class="input">
                <option v-for="option in languages" :key="option.code" :value="option.code">
                  {{ option.label }}
                </option>
              </select>
            </div>
            <div class="form-field">
              <label>Territory</label>
              <input v-model="territory" type="text" class="input" placeholder="e.g., US, GB, DE" />
            </div>
            <div class="form-field">
              <label for="composition-time">Time</label>
              <input
                id="composition-time"
                v-model="compositionTime"
                type="datetime-local"
                :step="timeStep"
                class="input"
                @input="timeEdited = true"
              />
            </div>
          </div>
        </div>

        <!-- medblocks-ui Form -->
        <div v-if="isReady" class="form-section">
          <h3>Composition Data</h3>
          <div v-if="formGenerationFailed" class="error-banner" role="alert">
            The form for this template could not be generated, so there are no fields to fill in.
            Nothing has been changed on the server.
          </div>
          <mb-auto-form
            v-show="!formGenerationFailed"
            ref="mbFormRef"
            @mb-submit="handleMbSubmit"
            @input="handleFormEdited"
            @mb-input="handleFormEdited"
            @sl-change="handleFormEdited"
            @sl-change.capture="cycleBoolean"
            @click="scheduleSync"
            @mb-connect="clearValidation"
          />
        </div>

        <div v-else-if="formLibraryMissing" class="error-banner library-missing" role="alert">
          The form fields could not be loaded from unpkg.com. Check your internet connection.
          <button type="button" class="btn btn-sm" @click="reloadApp">Reload</button>
        </div>

        <div v-else class="loading">
          <p v-if="!serverStore.activeServerId">No server selected</p>
          <p v-else-if="!templateStore.selectedWebTemplate">Loading template...</p>
          <p v-else-if="!selectedEhrId">Please select an EHR above</p>
          <p v-else>Initializing form...</p>
        </div>

        <div ref="feedbackRef">
          <div v-if="submitError" class="error-banner submit-feedback" role="alert">
            {{ submitError }}
          </div>
          <output v-if="success" class="success-banner submit-feedback">
            {{ success }}
          </output>
          <CompositionValidationResult v-if="validationResult" :result="validationResult" />
          <div v-if="validationFailure" class="error-banner validation-failure" role="alert">
            {{ validationFailure }}
          </div>
        </div>

        <!-- Request/Response Details -->
        <div v-if="requestSummaryLine" class="details-section">
          <h3>Request</h3>
          <pre class="details-summary-line">{{ requestSummaryLine }}</pre>
          <JsonViewer v-if="requestPayload !== null" :value="requestPayload" />
        </div>
        <div v-if="responseSummaryLine" class="details-section">
          <h3>Response</h3>
          <pre class="details-summary-line">{{ responseSummaryLine }}</pre>
          <JsonViewer v-if="responsePayload !== null" :value="responsePayload" />
        </div>
      </div>

      <!-- Submit -->
      <div class="form-actions">
        <p v-if="missingToSubmit" class="submit-hint">{{ missingToSubmit }}</p>
        <button class="btn btn-secondary" @click="router.back()">Cancel</button>
        <!-- No EHR needed: nothing is stored. -->
        <button
          v-if="canValidate"
          type="button"
          class="btn"
          :disabled="
            !isReady ||
            formGenerationFailed ||
            validating ||
            loading ||
            (isEditMode && editLoadFailed)
          "
          data-tooltip="Check this composition on the server without saving it"
          @click="handleValidate"
        >
          {{ validating ? "Validating..." : "Validate" }}
        </button>
        <button
          class="btn btn-primary"
          @click="handleSubmit"
          :disabled="
            !selectedEhrId ||
            !composerName.trim() ||
            !isReady ||
            formGenerationFailed ||
            loading ||
            (isEditMode && editLoadFailed)
          "
        >
          {{ loading ? "Submitting..." : isEditMode ? "Update Composition" : "Create Composition" }}
        </button>
      </div>
    </div>

    <!-- FLAT Preview Panel -->
    <div v-if="showPreview" class="preview-panel">
      <div class="preview-header">
        <h3>FLAT JSON Preview</h3>
        <button
          type="button"
          class="preview-close"
          aria-label="Close FLAT preview"
          data-tooltip="Close"
          @click="showPreview = false"
        >
          &times;
        </button>
      </div>
      <div class="preview-json">
        <JsonViewer :value="previewData" />
      </div>
    </div>

    <ConfirmDialog
      v-if="showResetConfirm"
      title="Reset this form?"
      confirm-label="Reset form"
      id-prefix="reset-composition"
      @confirm="handleReset"
      @cancel="showResetConfirm = false"
    >
      {{
        isEditMode
          ? "Your changes will be replaced by the saved composition."
          : "Everything you entered will be cleared."
      }}
    </ConfirmDialog>

    <!-- EHR Create Dialog -->
    <EhrCreateDialog
      :open="showEhrDialog"
      @close="showEhrDialog = false"
      @created="handleEhrCreated"
    />
  </div>
</template>

<style scoped>
.composition-form {
  display: flex;
  height: 100%;
  overflow: hidden;
}

.form-column {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.form-container {
  flex: 1;
  overflow-y: auto;
  padding: 24px;
}

.form-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 24px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--color-border);
}

.form-header h1 {
  font-size: 24px;
  font-weight: 600;
  margin: 0;
}

.header-actions {
  display: flex;
  gap: 8px;
}

.error-banner {
  padding: 12px 16px;
  background: rgba(255, 90, 90, 0.1);
  border: 1px solid rgba(255, 90, 90, 0.3);
  border-radius: var(--radius);
  color: var(--color-error);
  font-size: 13px;
  margin-bottom: 16px;
}

.validation-failure {
  margin: 16px 0 0;
}

.success-banner {
  padding: 12px 16px;
  background: rgba(100, 255, 218, 0.1);
  border: 1px solid rgba(100, 255, 218, 0.3);
  border-radius: var(--radius);
  color: var(--color-success);
  font-size: 13px;
  margin-bottom: 16px;
}

.form-section {
  margin-bottom: 32px;
}

.form-section h3 {
  font-size: 16px;
  font-weight: 600;
  margin-bottom: 16px;
  color: var(--color-text-secondary);
}

.ehr-selector {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  align-items: center;
}

.ehr-selector .ehr-select {
  flex: 1;
  min-width: 220px;
}

.context-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(max(220px, 40%), 1fr));
  gap: 16px;
}

.form-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.form-field label {
  font-size: 13px;
  font-weight: 500;
  color: var(--color-text-secondary);
}

.form-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 12px;
  padding: 12px 24px;
  border-top: 1px solid var(--color-border);
}

.details-section {
  margin-top: 24px;
  padding-top: 24px;
  border-top: 1px solid var(--color-border);
}

.details-section h3 {
  font-size: 14px;
  font-weight: 600;
  margin-bottom: 12px;
  color: var(--color-text-secondary);
}

.details-summary-line {
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
  color: var(--color-text-secondary);
  margin-bottom: 8px;
}

.preview-panel {
  width: min(400px, 40%);
  flex-shrink: 0;
  border-left: 1px solid var(--color-border);
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
}

.preview-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px;
  border-bottom: 1px solid var(--color-border);
}

.preview-close {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  margin: -4px 0;
  background: none;
  border: none;
  border-radius: var(--radius);
  color: var(--color-text-muted);
  font-size: 20px;
  cursor: pointer;
}

.preview-close:hover,
.preview-close:focus-visible {
  color: var(--color-text);
  background: var(--color-bg-secondary);
}

.preview-header h3 {
  font-size: 14px;
  font-weight: 600;
  margin: 0;
}

.preview-json {
  flex: 1;
  overflow-y: auto;
  padding: 16px;
}

.loading {
  text-align: center;
  padding: 48px;
  color: var(--color-text-muted);
}

.draft-notice,
.library-missing {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.draft-notice {
  margin-bottom: 16px;
  font-size: 13px;
  color: var(--color-text-secondary);
}

.submit-hint {
  margin: 0 auto 0 0;
  align-self: center;
  font-size: 13px;
  color: var(--color-text-secondary);
}

.submit-feedback {
  display: block;
  margin: 16px 0 0;
}
</style>
