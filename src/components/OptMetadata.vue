<script setup lang="ts">
import { computed, ref } from "vue";
import LifecycleBadge from "./LifecycleBadge.vue";
import CopyButton from "./CopyButton.vue";
import CaretIcon from "./CaretIcon.vue";
import CollapsibleSection from "./CollapsibleSection.vue";
import ReadableTime from "./ReadableTime.vue";

interface OptMetadata {
  originalAuthor: {
    name?: string;
    organisation?: string;
    email?: string;
    date?: string;
  };
  otherContributors: string[];
  lifecycleState?: string;
  lifecycleStatePresent: boolean;
  details?: string;
  otherDetails: Record<string, string>;
}

const props = defineProps<{
  optXml: string;
  /** Template ID, shown as the first metadata row with a copy button. */
  templateId?: string;
}>();

const metadataExpanded = ref(true);
const technicalExpanded = ref(false);
const descriptionExpanded = ref(false);

const metadata = computed<OptMetadata | null>(() => {
  try {
    const parser = new DOMParser();
    const xmlDoc = parser.parseFromString(props.optXml, "text/xml");

    // Check for parse errors
    const parseError = xmlDoc.querySelector("parsererror");
    if (parseError) {
      console.warn("XML parsing error:", parseError.textContent);
      return null;
    }

    const description = xmlDoc.querySelector("description");
    if (!description) {
      return null;
    }

    // Extract original author details
    const originalAuthor: OptMetadata["originalAuthor"] = {};
    const authorElements = description.querySelectorAll("original_author");
    authorElements.forEach((el) => {
      const id = el.getAttribute("id");
      const value = el.textContent?.trim();
      if (id && value) {
        originalAuthor[id as keyof typeof originalAuthor] = value;
      }
    });

    // Extract other contributors
    const otherContributors: string[] = [];
    const contributorElements = description.querySelectorAll("other_contributors");
    contributorElements.forEach((el) => {
      const value = el.textContent?.trim();
      if (value) {
        // Split by comma if multiple contributors in one element
        const contributors = value.split(",").map((c) => c.trim());
        otherContributors.push(...contributors);
      }
    });

    // Extract lifecycle state
    const lifecycleStateElement = description.querySelector("lifecycle_state");
    const lifecycleStatePresent = lifecycleStateElement !== null;
    const lifecycleState = lifecycleStateElement?.textContent?.trim();

    // Extract details/purpose - look for <purpose> element within <details>
    let details: string | undefined;
    const detailsElement = description.querySelector("description > details");
    if (detailsElement) {
      const purposeElement = detailsElement.querySelector("purpose");
      if (purposeElement) {
        const purposeText = purposeElement.textContent?.trim();
        // Only use purpose if it's meaningful (not "Not Specified", etc.)
        if (purposeText && purposeText.toLowerCase() !== "not specified") {
          details = purposeText;
        }
      }
    }

    // Extract other_details
    const otherDetails: Record<string, string> = {};
    const otherDetailsElements = description.querySelectorAll("other_details");
    otherDetailsElements.forEach((el) => {
      const id = el.getAttribute("id");
      const value = el.textContent?.trim();
      if (id) {
        otherDetails[id] = value || "";
      }
    });

    return {
      originalAuthor,
      otherContributors,
      lifecycleState,
      lifecycleStatePresent,
      details,
      otherDetails,
    };
  } catch (error) {
    console.error("Error parsing OPT metadata:", error);
    return null;
  }
});

const authorDisplay = computed(() => {
  const author = metadata.value?.originalAuthor;
  if (!author) return null;

  const parts = [];
  if (author.name) parts.push(author.name);
  if (author.organisation) parts.push(`(${author.organisation})`);

  return parts.length > 0 ? parts.join(" ") : null;
});

const technicalMetadata = computed(() => {
  const details = metadata.value?.otherDetails || {};
  const items: { label: string; value: string; monospace?: boolean }[] = [];

  if (details["MD5-CAM-1.0.1"]) {
    items.push({ label: "MD5-CAM-1.0.1", value: details["MD5-CAM-1.0.1"], monospace: true });
  }
  if (details["PARENT:MD5-CAM-1.0.1"]) {
    items.push({
      label: "PARENT:MD5-CAM-1.0.1",
      value: details["PARENT:MD5-CAM-1.0.1"],
      monospace: true,
    });
  }
  if (details["sem_ver"]) {
    items.push({ label: "Semantic Version", value: details["sem_ver"] });
  }
  if (details["original_namespace"]) {
    items.push({
      label: "Original Namespace",
      value: details["original_namespace"],
      monospace: true,
    });
  }
  if (
    details["custodian_namespace"] &&
    details["custodian_namespace"] !== details["original_namespace"]
  ) {
    items.push({
      label: "Custodian Namespace",
      value: details["custodian_namespace"],
      monospace: true,
    });
  }
  if (details["build_uid"]) {
    items.push({ label: "Build UID", value: details["build_uid"], monospace: true });
  }
  if (details["Generated By"]) {
    items.push({ label: "Generated By", value: details["Generated By"] });
  }

  // Add any remaining other_details that aren't in the known list
  const knownKeys = [
    "MD5-CAM-1.0.1",
    "PARENT:MD5-CAM-1.0.1",
    "sem_ver",
    "original_namespace",
    "custodian_namespace",
    "build_uid",
    "Generated By",
    "licence",
    "custodian_organisation",
    "original_publisher",
  ];

  Object.entries(details).forEach(([key, value]) => {
    if (!knownKeys.includes(key) && value) {
      items.push({ label: key, value });
    }
  });

  return items;
});

const shouldShowDescription = computed(() => {
  return metadata.value?.details && metadata.value.details.length > 0;
});

const descriptionPreview = computed(() => {
  const details = metadata.value?.details;
  if (!details) return "";

  const maxLength = 150;
  if (details.length <= maxLength) return details;

  return details.substring(0, maxLength) + "...";
});
</script>

<template>
  <div class="opt-metadata">
    <div v-if="!metadata" class="metadata-empty">
      <p>This template has no metadata</p>
    </div>

    <div v-else class="metadata-container">
      <h3 class="metadata-heading">
        <button
          type="button"
          class="metadata-header"
          :aria-expanded="metadataExpanded"
          aria-controls="opt-metadata-content"
          @click="metadataExpanded = !metadataExpanded"
        >
          <CaretIcon :direction="metadataExpanded ? 'down' : 'right'" :size="12" />
          Template Metadata
        </button>
      </h3>

      <div v-show="metadataExpanded" id="opt-metadata-content" class="metadata-content">
        <template v-if="metadataExpanded">
          <!-- Primary Metadata -->
          <div class="metadata-section">
            <div v-if="templateId" class="metadata-row">
              <span class="metadata-label">Template ID:</span>
              <span class="metadata-value template-id-value">{{ templateId }}</span>
              <CopyButton :text="templateId" title="Copy template ID" />
            </div>

            <div v-if="metadata.lifecycleStatePresent" class="metadata-row">
              <span class="metadata-label">Lifecycle:</span>
              <LifecycleBadge :value="metadata.lifecycleState" />
            </div>

            <div v-if="authorDisplay" class="metadata-row">
              <span class="metadata-label">Author:</span>
              <span class="metadata-value">
                <a
                  v-if="metadata.originalAuthor.email"
                  :href="`mailto:${metadata.originalAuthor.email}`"
                  class="author-link"
                >
                  {{ authorDisplay }}
                </a>
                <span v-else>{{ authorDisplay }}</span>
                <span v-if="metadata.originalAuthor.email" class="author-email">
                  {{ metadata.originalAuthor.email }}
                </span>
              </span>
            </div>

            <div v-if="metadata.originalAuthor.date" class="metadata-row">
              <span class="metadata-label">Date:</span>
              <span class="metadata-value"
                ><ReadableTime :value="metadata.originalAuthor.date"
              /></span>
            </div>

            <div v-if="metadata.otherContributors.length > 0" class="metadata-row">
              <span class="metadata-label">Contributors:</span>
              <span class="metadata-value">{{ metadata.otherContributors.join(", ") }}</span>
            </div>

            <div
              v-if="
                metadata.otherDetails.custodian_organisation &&
                metadata.otherDetails.custodian_organisation !==
                  metadata.originalAuthor.organisation
              "
              class="metadata-row"
            >
              <span class="metadata-label">Custodian:</span>
              <span class="metadata-value">{{ metadata.otherDetails.custodian_organisation }}</span>
            </div>

            <div v-if="metadata.otherDetails.original_publisher" class="metadata-row">
              <span class="metadata-label">Publisher:</span>
              <span class="metadata-value">{{ metadata.otherDetails.original_publisher }}</span>
            </div>
          </div>

          <!-- Description/Purpose -->
          <div v-if="shouldShowDescription" class="metadata-section">
            <div class="description-container">
              <div class="description-text" :class="{ expanded: descriptionExpanded }">
                {{ descriptionExpanded ? metadata.details : descriptionPreview }}
              </div>
              <button
                v-if="metadata.details && metadata.details.length > 150"
                class="btn-text"
                @click="descriptionExpanded = !descriptionExpanded"
              >
                {{ descriptionExpanded ? "Show less" : "Show more..." }}
              </button>
            </div>
          </div>

          <!-- Technical Metadata (Collapsible) -->
          <div v-if="technicalMetadata.length > 0" class="metadata-section">
            <CollapsibleSection v-model:open="technicalExpanded" title="Technical Metadata">
              <div v-for="item in technicalMetadata" :key="item.label" class="technical-row">
                <span class="technical-key">{{ item.label }}:</span>
                <span class="technical-value" :class="{ monospace: item.monospace }">
                  {{ item.value }}
                </span>
                <CopyButton v-if="item.monospace && item.value" :text="item.value" />
              </div>
            </CollapsibleSection>
          </div>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.opt-metadata {
  margin-bottom: 24px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  background: var(--color-surface);
}

.metadata-empty {
  padding: 24px;
  text-align: center;
  color: var(--color-text-muted);
  font-size: 13px;
}

.metadata-empty p {
  margin: 0;
}

.metadata-container {
  overflow: hidden;
}

.metadata-heading {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
  color: var(--color-text-secondary);
}

/* The heading's toggle is a real button (keyboard + aria-expanded); it keeps
   the full-width header bar look. */
.metadata-header {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 12px 16px;
  background: none;
  border: none;
  border-bottom: 1px solid var(--color-border);
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
  user-select: none;
  transition: background 0.15s;
}

.metadata-header:hover {
  background: rgba(255, 255, 255, 0.02);
}

.metadata-header:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: -2px;
}

.metadata-content {
  padding: 16px;
}

.metadata-section {
  margin-bottom: 16px;
}

.metadata-section:last-child {
  margin-bottom: 0;
}

.metadata-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 0;
  font-size: 13px;
}

.metadata-label {
  font-weight: 500;
  color: var(--color-text-secondary);
  min-width: 100px;
}

.metadata-value {
  color: var(--color-text);
}

.template-id-value {
  font-family: var(--font-mono);
  font-size: 12px;
  word-break: break-all;
}

.author-link {
  color: var(--color-primary);
  text-decoration: none;
}

.author-link:hover {
  text-decoration: underline;
}

.author-email {
  margin-left: 6px;
  color: var(--color-text-muted);
  font-size: 12px;
}

.description-container {
  padding: 12px;
  background: rgba(0, 0, 0, 0.2);
  border-radius: var(--radius);
  border-left: 3px solid var(--color-primary);
}

.description-text {
  font-size: 13px;
  line-height: 1.6;
  color: var(--color-text-secondary);
  margin-bottom: 8px;
  white-space: pre-wrap;
}

.description-text.expanded {
  max-height: none;
}

.btn-text {
  background: none;
  border: none;
  color: var(--color-primary);
  font-size: 12px;
  cursor: pointer;
  padding: 0;
  text-decoration: underline;
}

.btn-text:hover {
  color: var(--color-primary);
}

.technical-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 0;
  font-size: 12px;
}

.technical-key {
  font-weight: 500;
  color: var(--color-text-muted);
  min-width: 180px;
}

.technical-value {
  color: var(--color-text-secondary);
  flex: 1;
  word-break: break-all;
}

.technical-value.monospace {
  font-family: var(--font-mono);
  font-size: 11px;
}
</style>
