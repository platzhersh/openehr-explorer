<script setup lang="ts">
// The one tooltip of the app (ADR-0040). Mounted once in App.vue; it listens at the
// document for any element carrying `data-tooltip` (plus optional `data-tooltip-desc`,
// `data-tooltip-keys`, `data-tooltip-placement`) and shows a styled bubble after a short
// hover/focus delay. Native `title` is never shown: it is swallowed and re-used as text.
//
// `position: fixed` so it can never add scrollable overflow to a container; only while a
// modal <dialog> is open is it promoted to the top layer (Popover API) so it shows above it. Position is
// measured after render and flipped/clamped to stay inside the window.
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import {
  computeTooltipPosition,
  readTooltipSpec,
  TOOLTIP_DELAY_MS,
  TOOLTIP_EDGE,
  TOOLTIP_WARM_DELAY_MS,
  TOOLTIP_WARM_WINDOW_MS,
  tooltipKeyLabel,
  type TooltipSpec,
} from "../lib/tooltip";
import { isMacPlatform } from "../lib/navShortcuts";
import { registerShowNow } from "../lib/tooltipControl";

const ID = "app-tooltip";
const SELECTOR = "[data-tooltip], [title]";
const mac = isMacPlatform();

const bubble = ref<HTMLElement | null>(null);
const spec = ref<TooltipSpec | null>(null);
const style = ref<Record<string, string>>({ left: "0px", top: "0px" });
const visible = ref(false);

let target: HTMLElement | null = null;
let showTimer: ReturnType<typeof setTimeout> | undefined;
let pendingTarget: HTMLElement | null = null;
let lastHiddenAt = 0;
let observer: MutationObserver | null = null;

/** Moves a native `title` into `data-tooltip` so the OS tooltip can never appear. */
function swallowTitle(el: HTMLElement) {
  const { title } = el;
  if (!title) return;
  if (title.trim() && !el.dataset.tooltip) el.dataset.tooltip = title;
  el.removeAttribute("title");
}

function findTarget(from: EventTarget | null): HTMLElement | null {
  if (!(from instanceof Element)) return null;
  const el = from.closest<HTMLElement>(SELECTOR);
  if (!el) return null;
  swallowTitle(el);
  return readTooltipSpec(el) ? el : null;
}

let addedDescribedBy = false;
/** Add/remove only this tooltip's id token, leaving other descriptions intact. */
function setDescribedBy(el: HTMLElement, on: boolean) {
  const tokens = (el.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
  const has = tokens.includes(ID);
  if (on && !has) tokens.push(ID);
  else if (!on && has) tokens.splice(tokens.indexOf(ID), 1);
  if (tokens.length) el.setAttribute("aria-describedby", tokens.join(" "));
  else el.removeAttribute("aria-describedby");
}

function cancelTimer() {
  clearTimeout(showTimer);
  showTimer = undefined;
  pendingTarget = null;
}

function hide() {
  cancelTimer();
  observer?.disconnect();
  if (target) {
    if (addedDescribedBy) setDescribedBy(target, false);
    addedDescribedBy = false;
    target = null;
  }
  if (visible.value) lastHiddenAt = performance.now();
  visible.value = false;
  spec.value = null;
  releaseTopLayer();
}

/** The top layer (Popover API) is only needed above a modal <dialog>. Using it for every
 *  tooltip repainted the macOS window chrome (title bar colour flipped while a tooltip
 *  showed), so ordinary tooltips are plain `position: fixed` with a high z-index. */
function enterTopLayerIfModal() {
  const node = bubble.value;
  if (!node || !document.querySelector("dialog:modal")) return;
  node.setAttribute("popover", "manual");
  if (!node.matches(":popover-open")) node.showPopover?.();
}
function releaseTopLayer() {
  const node = bubble.value;
  if (!node?.hasAttribute("popover")) return;
  if (node.matches(":popover-open")) node.hidePopover?.();
  node.removeAttribute("popover");
}

async function reposition() {
  const el = target;
  const node = bubble.value;
  if (!el || !node || !spec.value) return;
  await nextTick();
  if (target !== el) return;
  const a = el.getBoundingClientRect();
  const t = node.getBoundingClientRect();
  const pos = computeTooltipPosition(
    { left: a.left, top: a.top, width: a.width, height: a.height },
    { width: t.width, height: t.height },
    { width: document.documentElement.clientWidth, height: document.documentElement.clientHeight },
    spec.value.placement,
  );
  style.value = { left: `${pos.left}px`, top: `${pos.top}px` };
  visible.value = true;
}

async function show(el: HTMLElement) {
  const next = readTooltipSpec(el);
  if (!next) return hide();
  target = el;
  spec.value = next;
  // Only explanatory tooltips (more than the accessible name) are announced as a description.
  if (next.description || next.keys) {
    addedDescribedBy = !(el.getAttribute("aria-describedby") ?? "").split(/\s+/).includes(ID);
    setDescribedBy(el, true);
  }
  await nextTick();
  enterTopLayerIfModal();
  await reposition();
  // Keep the text live (e.g. "Copy" → "Copied!") while it is open.
  observer?.disconnect();
  observer = new MutationObserver(() => {
    if (target !== el) return;
    const updated = readTooltipSpec(el);
    if (!updated) return hide();
    spec.value = updated;
    void reposition();
  });
  observer.observe(el, {
    attributes: true,
    attributeFilter: ["data-tooltip", "data-tooltip-desc", "data-tooltip-keys", "title"],
  });
}

function schedule(el: HTMLElement) {
  if (el === target || el === pendingTarget) return;
  hide();
  const warm = performance.now() - lastHiddenAt < TOOLTIP_WARM_WINDOW_MS;
  // Switching between neighbouring controls while one is open should feel instant too.
  pendingTarget = el;
  showTimer = setTimeout(() => void show(el), warm ? TOOLTIP_WARM_DELAY_MS : TOOLTIP_DELAY_MS);
}

function onPointerOver(e: PointerEvent) {
  if (e.pointerType === "touch") return;
  const el = findTarget(e.target);
  if (!el) return hide();
  if (target === el || pendingTarget === el) return;
  schedule(el);
}
function onPointerOut(e: PointerEvent) {
  const to = e.relatedTarget;
  const current = target ?? pendingTarget;
  if (to instanceof Node && current?.contains(to)) return;
  if (to instanceof Element && current && findTarget(to) === current) return;
  hide();
}
function onFocusIn(e: FocusEvent) {
  const el = findTarget(e.target);
  // Mouse focus is covered by hover; keyboard focus gets the tooltip too.
  if (el?.matches(":focus-visible")) schedule(el as HTMLElement);
}
function onKeyDown(e: KeyboardEvent) {
  if (e.key === "Escape") hide();
}

const WINDOW_HIDE = ["pointerdown", "wheel", "blur", "resize"] as const;

onMounted(() => {
  document.addEventListener("pointerover", onPointerOver);
  document.addEventListener("pointerout", onPointerOut);
  document.addEventListener("focusin", onFocusIn);
  document.addEventListener("focusout", hide);
  document.addEventListener("keydown", onKeyDown, true);
  // Scrolling any container moves the anchor out from under the bubble.
  document.addEventListener("scroll", hide, true);
  for (const name of WINDOW_HIDE) window.addEventListener(name, hide, true);
  registerShowNow((el) => {
    swallowTitle(el);
    hide();
    void show(el);
  });
});
onBeforeUnmount(() => {
  hide();
  document.removeEventListener("pointerover", onPointerOver);
  document.removeEventListener("pointerout", onPointerOut);
  document.removeEventListener("focusin", onFocusIn);
  document.removeEventListener("focusout", hide);
  document.removeEventListener("keydown", onKeyDown, true);
  document.removeEventListener("scroll", hide, true);
  for (const name of WINDOW_HIDE) window.removeEventListener(name, hide, true);
  registerShowNow(null);
});
</script>

<template>
  <div
    :id="ID"
    ref="bubble"
    class="app-tooltip"
    :class="{ visible }"
    role="tooltip"
    :style="{ ...style, '--tooltip-edge': `${TOOLTIP_EDGE}px` }"
  >
    <template v-if="spec">
      <div class="app-tooltip-head">
        <span class="app-tooltip-label">{{ spec.label }}</span>
        <span v-if="spec.keys" class="app-tooltip-keys">
          <kbd v-for="(k, i) in spec.keys" :key="i">{{ tooltipKeyLabel(k, mac) }}</kbd>
        </span>
      </div>
      <div v-if="spec.description" class="app-tooltip-desc">{{ spec.description }}</div>
    </template>
  </div>
</template>

<style>
/* Unscoped on purpose: the bubble lives in the top layer, outside any component tree. */
.app-tooltip {
  /* Reset the UA [popover] box (centred, bordered, scrolling). */
  inset: auto;
  margin: 0;
  overflow: visible;
  position: fixed;
  z-index: 10000;
  width: max-content;
  max-width: min(320px, calc(100vw - 2 * var(--tooltip-edge, 8px)));
  padding: 6px 10px;
  border-radius: 6px;
  background: var(--color-bg-secondary);
  border: 1px solid var(--color-border);
  color: var(--color-text);
  font-size: 12px;
  line-height: 1.4;
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.4);
  pointer-events: none;
  overflow-wrap: anywhere;
  /* Measured while invisible, then revealed in place. */
  opacity: 0;
  transition: opacity 0.12s ease;
}
.app-tooltip.visible {
  opacity: 1;
}
.app-tooltip-head {
  display: flex;
  align-items: baseline;
  gap: 10px;
  justify-content: space-between;
}
.app-tooltip-label {
  font-weight: 600;
}
.app-tooltip-keys {
  display: inline-flex;
  gap: 3px;
  flex-shrink: 0;
}
.app-tooltip-keys kbd {
  font-family: var(--font-mono, ui-monospace, monospace);
  font-size: 10.5px;
  padding: 0 5px;
  border-radius: 4px;
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text-secondary);
}
.app-tooltip-desc {
  margin-top: 2px;
  color: var(--color-text-secondary);
  font-size: 11.5px;
  font-weight: 400;
}
@media (prefers-reduced-motion: reduce) {
  .app-tooltip {
    transition: none;
  }
}
</style>
