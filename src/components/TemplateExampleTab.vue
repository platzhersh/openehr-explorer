<script setup lang="ts">
// Example tab of the Template Browser: fetches the CDR's example composition for a
// template with a chosen format, type and detail level, and shows it read-only.
// Options are remembered per server profile (src/lib/templateExample.ts).
import { computed, onUnmounted, reactive, ref, watch } from "vue";
import { isNavigationFailure, useRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { useTemplateStore } from "../stores/template";
import { useAnalytics } from "../composables/useAnalytics";
import {
  EXAMPLE_DETAIL_LEVELS,
  EXAMPLE_FORMATS,
  EXAMPLE_TYPES,
  clampToSupport,
  countLines,
  exampleSupport,
  exampleSyntax,
  loadExampleOptions,
  prettyJson,
  saveExampleOptions,
  type ExampleOptions,
} from "../lib/templateExample";
import type { ServerProfile } from "../stores/server";
import JsonViewer from "./JsonViewer.vue";
import InfoTip from "./InfoTip.vue";
import XmlViewer from "./XmlViewer.vue";
import DismissibleError from "./DismissibleError.vue";

const props = defineProps<{
  serverId: string;
  serverType: ServerProfile["server_type"] | undefined;
  templateId: string;
}>();

const router = useRouter();
const templateStore = useTemplateStore();
const analytics = useAnalytics();

const support = computed(() => exampleSupport(props.serverType));
const options = reactive<ExampleOptions>(loadOptions());

const loading = ref(false);
const error = ref<string | null>(null);
const body = ref<string | null>(null);
// Options the shown example was fetched with, so the viewer and "Use" stay correct
// while the user changes the controls without pressing Show again.
const shownOptions = ref<ExampleOptions | null>(null);
const preparing = ref(false);

// Drops a reply for a template/server the user has since left, or a superseded click.
let requestId = 0;

function loadOptions(): ExampleOptions {
  return clampToSupport(loadExampleOptions(props.serverId), exampleSupport(props.serverType));
}

function reset() {
  requestId++;
  Object.assign(options, loadOptions());
  loading.value = false;
  error.value = null;
  body.value = null;
  shownOptions.value = null;
}

watch(() => [props.serverId, props.templateId, props.serverType], reset);
// Leaving the tab mid-fetch must not navigate to the form or stash an example later.
onUnmounted(() => {
  requestId++;
});

// A server that follows ITS-REST picks the representation from `Accept`, so a FLAT
// request can come back as canonical JSON (RM objects carry `_type`). Say so instead
// of labelling it FLAT or handing it to the form's FLAT import.
function checkRepresentation(format: ExampleOptions["format"], text: string): void {
  if (format !== "FLAT") return;
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    throw new Error("The server did not return JSON for the FLAT example");
  }
  if (parsed && typeof parsed === "object" && "_type" in parsed) {
    throw new Error(
      "The server returned canonical JSON instead of FLAT; it may not offer FLAT examples",
    );
  }
}
watch(options, () => saveExampleOptions(props.serverId, { ...options }));

function fetchExample(opts: ExampleOptions): Promise<string> {
  return invoke<string>("get_template_example", {
    serverId: props.serverId,
    templateId: props.templateId,
    format: opts.format,
    exampleType: opts.type,
    // Better has no detail level; leave it to the default there.
    detailLevel: support.value.detailLevel ? opts.detailLevel : undefined,
  });
}

async function show() {
  const run = ++requestId;
  const requested = { ...options };
  loading.value = true;
  error.value = null;
  try {
    const text = await fetchExample(requested);
    if (run !== requestId) return;
    checkRepresentation(requested.format, text);
    body.value = exampleSyntax(requested.format) === "json" ? prettyJson(text) : text;
    shownOptions.value = requested;
    void analytics.track("template_example_shown", { format: requested.format.toLowerCase() });
  } catch (e) {
    if (run !== requestId) return;
    // Keep the previous example on screen, if any: the other options stay usable.
    error.value = String(e);
  } finally {
    if (run === requestId) loading.value = false;
  }
}

const syntax = computed(() =>
  shownOptions.value ? exampleSyntax(shownOptions.value.format) : null,
);
const parsedJson = computed<unknown>(() => {
  if (syntax.value !== "json" || body.value === null) return undefined;
  try {
    return JSON.parse(body.value);
  } catch {
    return undefined;
  }
});
const lineCount = computed(() => countLines(body.value ?? ""));

// The composition form works on FLAT. For another format, fetch the FLAT example
// with the same type and detail level.
async function useInNewComposition() {
  if (!shownOptions.value || preparing.value) return;
  const run = requestId;
  preparing.value = true;
  error.value = null;
  try {
    const shown = shownOptions.value;
    const flatText =
      shown.format === "FLAT" && body.value !== null
        ? body.value
        : await fetchExample({ ...shown, format: "FLAT" });
    if (run !== requestId) return;
    checkRepresentation("FLAT", flatText);
    templateStore.pendingExample = {
      serverId: props.serverId,
      templateId: props.templateId,
      flat: JSON.parse(flatText) as Record<string, unknown>,
    };
    void analytics.track("compose_started_from_template");
    const failure = await router.push({
      name: "compose",
      params: { templateId: props.templateId },
    });
    // A navigation that didn't happen must not leave the example for a later form.
    if (isNavigationFailure(failure)) templateStore.pendingExample = null;
  } catch (e) {
    templateStore.pendingExample = null;
    if (run === requestId) error.value = `Could not prepare the example for the form: ${e}`;
  } finally {
    preparing.value = false;
  }
}
</script>

<template>
  <div class="example-tab">
    <form class="example-controls" @submit.prevent="show">
      <label class="field">
        <span class="field-label">Format</span>
        <select v-model="options.format" class="input" aria-label="Format">
          <option
            v-for="f in EXAMPLE_FORMATS"
            :key="f"
            :value="f"
            :disabled="!support.formats.includes(f)"
          >
            {{ f }}
          </option>
        </select>
      </label>
      <div class="field">
        <span class="field-label type-label">
          Type
          <InfoTip
            label="About Type"
            text="“output” adds the values the CDR fills in, such as uid and time_committed."
          />
        </span>
        <select v-model="options.type" class="input" aria-label="Type">
          <option v-for="t in EXAMPLE_TYPES" :key="t" :value="t">{{ t }}</option>
        </select>
      </div>
      <label class="field">
        <span class="field-label">Detail level</span>
        <select
          v-model="options.detailLevel"
          class="input"
          aria-label="Detail level"
          :disabled="!support.detailLevel"
        >
          <option v-for="d in EXAMPLE_DETAIL_LEVELS" :key="d" :value="d">{{ d }}</option>
        </select>
      </label>
      <button type="submit" class="btn btn-primary" :disabled="loading">
        {{ loading ? "Loading..." : "Show example" }}
      </button>
      <button
        type="button"
        class="btn"
        :disabled="!shownOptions || preparing"
        :data-tooltip="
          shownOptions && shownOptions.format !== 'FLAT'
            ? 'The composition form works on FLAT: this loads the FLAT example with the same type and detail level'
            : 'Open the composition form pre-filled with this example'
        "
        @click="useInNewComposition"
      >
        Use in new composition
      </button>
    </form>

    <p v-if="support.note" class="hint">{{ support.note }}</p>

    <DismissibleError v-if="error" @dismiss="error = null">{{ error }}</DismissibleError>

    <div v-if="body !== null" class="example-result">
      <div class="result-meta">
        <span>{{ lineCount }} {{ lineCount === 1 ? "line" : "lines" }}</span>
      </div>
      <div class="result-viewer">
        <XmlViewer v-if="syntax === 'xml'" :xml="body" />
        <JsonViewer v-else-if="parsedJson !== undefined" :value="parsedJson" />
        <pre v-else class="raw">{{ body }}</pre>
      </div>
    </div>
    <p v-else-if="!loading && !error" class="empty">
      Pick a format, type and detail level, then show the example.
    </p>
  </div>
</template>

<style scoped>
.type-label {
  display: flex;
  align-items: center;
  gap: 6px;
}
.type-label :deep(.info-tip) {
  margin: -3px 0;
}
.example-tab {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding-top: 16px;
  min-height: 0;
  flex: 1;
}
.example-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 12px;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.field-label {
  font-size: 12px;
  color: var(--color-text-secondary);
}
.hint,
.empty {
  margin: 0;
  font-size: 12px;
  color: var(--color-text-secondary);
}
.hint code {
  font-family: var(--font-mono);
}
.empty {
  padding: 32px 0;
  text-align: center;
  color: var(--color-text-muted);
}
.example-result {
  display: flex;
  flex-direction: column;
  gap: 4px;
  flex: 1;
  min-height: 0;
}
.result-meta {
  font-size: 12px;
  color: var(--color-text-secondary);
}
.result-viewer {
  flex: 1;
  min-height: 240px;
  display: flex;
  flex-direction: column;
}
.raw {
  margin: 0;
  overflow: auto;
  font-family: var(--font-mono);
  font-size: 12px;
}
</style>
