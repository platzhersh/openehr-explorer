<script setup lang="ts">
// Syntax-highlighted Python / JavaScript display for the "Copy as code"
// snippets (OEH-177). Mirrors BashViewer.vue: tokenize once (src/lib/code.ts),
// render the tokens as plain interpolation, never `v-html`.
import { computed } from "vue";
import { tokenizeCode, type CodeLanguage } from "../lib/code";
import CopyButton from "./CopyButton.vue";

const props = withDefaults(
  defineProps<{
    code: string;
    language: CodeLanguage;
    showLineNumbers?: boolean;
    copyTitle?: string;
  }>(),
  {
    showLineNumbers: true,
    copyTitle: "Copy to clipboard",
  },
);

defineEmits<{
  /** Re-emitted from the copy button once the code is on the clipboard. */
  copied: [];
}>();

const lines = computed(() => tokenizeCode(props.code, props.language));
</script>

<template>
  <div class="code-viewer">
    <div class="cv-copy-btn-wrap">
      <CopyButton
        :text="code"
        :title="copyTitle"
        size="md"
        variant="bordered"
        @copied="$emit('copied')"
      />
    </div>

    <div class="cv-scroll">
      <div class="cv-lines">
        <div v-for="(line, lineIndex) in lines" :key="lineIndex" class="cv-line">
          <span v-if="showLineNumbers" class="cv-line-number">{{ lineIndex + 1 }}</span>
          <span class="cv-content">
            <template v-for="(token, tokenIndex) in line.tokens" :key="tokenIndex">
              <span :class="`cv-${token.type}`">{{ token.text }}</span>
            </template>
          </span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.code-viewer {
  position: relative;
  font-family: var(--font-mono);
  font-size: 12px;
}
.cv-copy-btn-wrap {
  position: absolute;
  top: 4px;
  right: 4px;
  z-index: 1;
}
.cv-scroll {
  overflow-x: auto;
}
.cv-lines {
  display: flex;
  flex-direction: column;
  line-height: 1.6;
}
.cv-line {
  display: flex;
  align-items: flex-start;
  white-space: pre;
}
.cv-line-number {
  flex-shrink: 0;
  width: 3em;
  margin-right: 12px;
  text-align: right;
  color: var(--color-text-muted);
  user-select: none;
}
.cv-content {
  min-width: 0;
}
/* Same palette as BashViewer so the four snippet tabs look alike. */
.cv-keyword {
  color: #7aa7f5;
  font-weight: 600;
}
.cv-string {
  color: #a8cc8c;
}
.cv-number {
  color: #ffd93d;
}
.cv-comment {
  color: var(--color-text-muted);
  font-style: italic;
}
.cv-text {
  color: var(--color-text);
}
</style>
