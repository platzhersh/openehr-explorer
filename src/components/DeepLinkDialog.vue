<script setup lang="ts">
/**
 * Confirmation for `openehr-explorer://` links (OEH-174). Nothing from a link
 * is applied until the user confirms; what the link would do is shown first.
 * Also shows link errors and the result of an import as a dismissable notice.
 */
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import ConfirmDialog from "./ConfirmDialog.vue";
import ServerTypeBadge from "./ServerTypeBadge.vue";
import { tokenizeCode } from "../lib/code";
import { useDeepLinkStore } from "../stores/deepLink";
import { resolveCollectionUrl } from "../lib/deepLink";
import { SANDBOX_PRESETS } from "../lib/sandboxPresets";

const store = useDeepLinkStore();
const router = useRouter();
const notice = ref<string | null>(null);
const failure = ref<string | null>(null);
// A failure belongs to one link: forget it when that link is dismissed or replaced
// (a retry keeps the same pending object, so its error stays visible).
watch(
  () => store.pending,
  () => {
    failure.value = null;
  },
);

const title = computed(() => {
  switch (store.pending?.action.kind) {
    case "open-query":
      return "Open query from link?";
    case "add-server":
      return "Add server from link?";
    case "add-sandbox":
      return "Set up sandbox from link?";
    default:
      return "Import query collection from link?";
  }
});

const confirmLabel = computed(() => {
  switch (store.pending?.action.kind) {
    case "open-query":
      return "Open query";
    case "add-sandbox":
      return "Continue";
    case "add-server":
      return "Add server";
    default:
      return "Download and import";
  }
});

const sandbox = computed(() => {
  const action = store.pending?.action;
  return action?.kind === "add-sandbox"
    ? SANDBOX_PRESETS.find((p) => p.id === action.presetId)
    : undefined;
});

// What will actually be downloaded: a GitHub repo link is read from its raw file,
// so show that address and host rather than the link's own.
const collectionTarget = computed(() => {
  const action = store.pending?.action;
  if (action?.kind !== "open-collection") return "";
  return resolveCollectionUrl(action.url) ?? action.url;
});

const collectionHost = computed(() => {
  try {
    return new URL(collectionTarget.value).host;
  } catch {
    return collectionTarget.value;
  }
});

// The whole query is shown (scrollable): what is confirmed is what is applied.
const preview = computed(() =>
  store.pending?.action.kind === "open-query" ? store.pending.action.aql : "",
);
// Highlighted as plain spans (never v-html): the text is untrusted link input.
const previewLines = computed(() => tokenizeCode(preview.value, "aql"));

async function confirm() {
  failure.value = null;
  try {
    const outcome = await store.apply();
    if (!outcome) return;
    notice.value = outcome.message ?? null;
    await router.push({ path: outcome.route, query: outcome.query });
  } catch (e) {
    failure.value = e instanceof Error ? e.message : String(e);
  }
}

function closeNotice() {
  notice.value = null;
  failure.value = null;
  // Closing a "link ignored" notice must not cancel the dialog still waiting.
  if (store.pending) store.error = null;
  else store.dismiss();
}
</script>

<template>
  <ConfirmDialog
    v-if="store.pending"
    :title="title"
    :confirm-label="confirmLabel"
    variant="primary"
    id-prefix="deep-link"
    @confirm="confirm"
    @cancel="store.dismiss()"
  >
    <p class="intro">
      A link asked openEHR Explorer to do this. Only continue if you trust where it came from.
    </p>

    <template v-if="store.pending.action.kind === 'open-query'">
      <p v-if="store.pending.action.title" class="strong">{{ store.pending.action.title }}</p>
      <pre
        class="code"
      ><template v-for="(line, lineIndex) in previewLines" :key="lineIndex"><span v-for="(token, tokenIndex) in line.tokens" :key="tokenIndex" :class="`tok-${token.type}`">{{ token.text }}</span>{{ lineIndex < previewLines.length - 1 ? "\n" : "" }}</template></pre>
      <p class="hint">It replaces the text in the AQL editor. Nothing is run.</p>
    </template>

    <template v-else-if="store.pending.action.kind === 'add-server'">
      <dl class="facts">
        <dt>Name</dt>
        <dd>{{ store.pending.action.name }}</dd>
        <dt>URL</dt>
        <dd class="mono">{{ store.pending.action.baseUrl }}</dd>
        <dt>Type</dt>
        <dd><ServerTypeBadge :server-type="store.pending.action.serverType" /></dd>
      </dl>
      <p class="hint">No credentials are included. Add them afterwards if the server needs any.</p>
    </template>

    <template v-else-if="store.pending.action.kind === 'add-sandbox' && sandbox">
      <dl class="facts">
        <dt>Name</dt>
        <dd>{{ sandbox.name }}</dd>
        <dt>URL</dt>
        <dd class="mono">{{ sandbox.base_url }}</dd>
      </dl>
      <p class="hint">{{ sandbox.description }} No credentials are included in the link.</p>
    </template>

    <template v-else-if="store.pending.action.kind === 'open-collection'">
      <dl class="facts">
        <dt>From</dt>
        <dd class="mono">{{ collectionHost }}</dd>
        <dt>URL</dt>
        <dd class="mono">{{ collectionTarget }}</dd>
      </dl>
      <p class="hint">
        Nothing is downloaded until you continue. Then the queries in the file are added to your
        saved queries.
      </p>
    </template>

    <p v-if="failure" class="error-msg" role="alert">{{ failure }}</p>
  </ConfirmDialog>

  <div v-if="store.error || notice" class="deep-link-notice" :class="{ error: store.error }">
    <span :role="store.error ? 'alert' : 'status'">{{ store.error ?? notice }}</span>
    <button type="button" class="btn btn-secondary" @click="closeNotice">Dismiss</button>
  </div>
</template>

<style scoped>
.intro,
.hint {
  color: var(--color-text-secondary);
  font-size: 13px;
  margin: 8px 0;
}
.strong {
  font-weight: 600;
  margin: 8px 0 4px;
}
.tok-keyword {
  color: #7aa7f5;
  font-weight: 600;
}
.tok-string {
  color: #a8cc8c;
}
.tok-number {
  color: #ffd93d;
}
.tok-comment {
  color: var(--color-text-muted);
  font-style: italic;
}
.code {
  background: var(--color-bg-secondary);
  border-radius: 6px;
  padding: 8px 10px;
  max-height: 200px;
  overflow: auto;
  font-family: var(--font-mono);
  font-size: 12px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.facts {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 4px 12px;
  margin: 8px 0;
}
.facts dt {
  color: var(--color-text-secondary);
}
.mono {
  font-family: var(--font-mono);
  word-break: break-all;
}
.deep-link-notice {
  position: fixed;
  right: 16px;
  bottom: 16px;
  z-index: 1200;
  display: flex;
  gap: 12px;
  align-items: center;
  padding: 10px 14px;
  border-radius: 8px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  max-width: 420px;
}
.deep-link-notice.error {
  border-color: var(--color-error);
}
</style>
