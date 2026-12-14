<script setup lang="ts">
/**
 * Command palette (Ctrl/Cmd+K): type to filter quick actions, ↑/↓ to move,
 * Enter to run. Commands that need a value (e.g. "Search EHRs") switch the
 * input into a prompt for it; Enter then navigates with that value, Backspace
 * on an empty prompt goes back to the list, Escape closes.
 */
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { filterCommands, type PaletteCommand } from "../lib/commandPalette";
import { isMacPlatform } from "../lib/navShortcuts";

const emit = defineEmits<{ close: [] }>();

const router = useRouter();
const input = ref<HTMLInputElement | null>(null);
const text = ref("");
const active = ref(0);
// Set while asking a command for its value.
const pending = ref<PaletteCommand | null>(null);

const results = computed(() => (pending.value ? [] : filterCommands(text.value)));
const modifier = isMacPlatform() ? "⌘" : "Ctrl+";
const listId = "command-palette-list";

watch(text, () => (active.value = 0));

onMounted(() => input.value?.focus());

async function run(command: PaletteCommand, value = "") {
  emit("close");
  await router.push(command.to(value));
}

function choose(command: PaletteCommand) {
  if (command.prompt) {
    pending.value = command;
    text.value = "";
    void nextTick(() => input.value?.focus());
  } else {
    void run(command);
  }
}

function submit() {
  if (pending.value) {
    const value = text.value.trim();
    if (!value && !pending.value.prompt?.optional) return;
    void run(pending.value, value);
    return;
  }
  const command = results.value[active.value];
  if (command) choose(command);
}

function move(delta: number) {
  const n = results.value.length;
  if (n) active.value = (active.value + delta + n) % n;
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    emit("close");
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    move(1);
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    move(-1);
  } else if (e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    submit();
  } else if (e.key === "Backspace" && pending.value && !text.value) {
    pending.value = null;
  } else if (e.key === "Tab") {
    // Keep focus in the palette; the input is its only tab stop.
    e.preventDefault();
  }
}
</script>

<template>
  <Teleport to="body">
    <div class="palette-overlay" @mousedown.self="emit('close')">
      <dialog class="palette" open aria-label="Command palette">
        <div class="palette-input-row">
          <span v-if="pending" class="palette-chip">{{ pending.prompt?.label }}</span>
          <input
            ref="input"
            v-model="text"
            class="palette-input"
            type="text"
            autocomplete="off"
            spellcheck="false"
            :aria-controls="pending ? undefined : listId"
            :aria-label="pending ? pending.prompt?.label : 'Search commands'"
            :placeholder="pending ? pending.prompt?.placeholder : 'Type a command or page…'"
            @keydown="onKeydown"
          />
        </div>

        <ul v-if="!pending" :id="listId" class="palette-list">
          <li v-for="(command, i) in results" :key="command.id">
            <button
              type="button"
              class="palette-item"
              :class="{ active: i === active }"
              :aria-current="i === active"
              tabindex="-1"
              @mousemove="active = i"
              @click="choose(command)"
            >
              <span class="palette-label">{{ command.label }}</span>
              <span v-if="command.prompt" class="palette-hint">…</span>
              <kbd v-if="command.shortcutKey" class="palette-kbd">
                {{ modifier }}{{ command.shortcutKey }}
              </kbd>
            </button>
          </li>
          <li v-if="results.length === 0" class="palette-empty">No matching commands</li>
        </ul>
        <p v-else class="palette-help">
          <kbd class="palette-kbd">Enter</kbd> to
          {{ pending.prompt?.optional ? "go (empty shows all)" : "go" }} ·
          <kbd class="palette-kbd">Backspace</kbd> to go back
        </p>
      </dialog>
    </div>
  </Teleport>
</template>

<style scoped>
.palette-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  justify-content: center;
  align-items: flex-start;
  padding-top: 14vh;
  z-index: 1200; /* above modals (1000) and confirm dialogs (1100) */
}

.palette {
  position: static;
  display: block;
  margin: 0;
  padding: 0;
  color: var(--color-text);
  width: 90%;
  max-width: 560px;
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.6);
  overflow: hidden;
}

.palette-input-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--color-border);
}

.palette-chip {
  flex-shrink: 0;
  font-size: 12px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--color-surface);
  color: var(--color-primary);
  border: 1px solid var(--color-border);
}

.palette-input {
  flex: 1;
  min-width: 0;
  background: transparent;
  border: none;
  outline: none;
  color: var(--color-text);
  font-family: var(--font-sans);
  font-size: 15px;
}

.palette-input::placeholder {
  color: var(--color-text-muted);
}

.palette-list {
  list-style: none;
  margin: 0;
  padding: 6px;
  max-height: 340px;
  overflow-y: auto;
}

.palette-item {
  display: flex;
  width: 100%;
  border: none;
  background: transparent;
  font-family: var(--font-sans);
  text-align: left;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: var(--radius);
  font-size: 13px;
  cursor: pointer;
  color: var(--color-text);
}

.palette-item.active {
  background: var(--color-surface-hover);
  outline: 1px solid var(--color-primary-dim);
}

.palette-label {
  flex: 1;
}

.palette-hint {
  color: var(--color-text-secondary);
}

.palette-kbd {
  font-family: var(--font-mono);
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  color: var(--color-text-secondary);
}

.palette-empty,
.palette-help {
  padding: 14px 16px;
  font-size: 13px;
  color: var(--color-text-secondary);
  margin: 0;
}
</style>
