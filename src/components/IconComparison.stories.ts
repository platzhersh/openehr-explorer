import type { Component } from "vue";
import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, within } from "storybook/test";
import {
  PhArrowLeft,
  PhBook,
  PhBrowser,
  PhCaretRight,
  PhCheck,
  PhClock,
  PhCompass,
  PhDatabase,
  PhDownloadSimple,
  PhFileText,
  PhFloppyDisk,
  PhFunnel,
  PhHardDrives,
  PhKey,
  PhLayout,
  PhLock,
  PhPencil,
  PhPlay,
  PhPlug,
  PhPlusCircle,
  PhShareNetwork,
  PhSparkle,
  PhSquaresFour,
  PhStar,
  PhTerminal,
  PhTextAlignLeft,
  PhTrash,
  PhTreeStructure,
} from "@phosphor-icons/vue";

// Current icons: every `*Icon.vue` in this folder.
const current = import.meta.glob<{ default: Component }>("./*Icon.vue", { eager: true });

// Closest Phosphor equivalent for each current icon.
const MAP: Record<string, Component> = {
  ArrowLeftIcon: PhArrowLeft,
  BookIcon: PhBook,
  CaretIcon: PhCaretRight,
  CheckIcon: PhCheck,
  ClockIcon: PhClock,
  CompassIcon: PhCompass,
  DashboardIcon: PhSquaresFour,
  DatabaseIcon: PhDatabase,
  DocumentIcon: PhFileText,
  DownloadIcon: PhDownloadSimple,
  DrawerStateIcon: PhBrowser,
  FilterIcon: PhFunnel,
  FormatIcon: PhTextAlignLeft,
  KeyIcon: PhKey,
  LockIcon: PhLock,
  PathsIcon: PhTreeStructure,
  PencilIcon: PhPencil,
  PlayIcon: PhPlay,
  PlugIcon: PhPlug,
  PlusIcon: PhPlusCircle,
  QueryIcon: PhTerminal,
  SaveIcon: PhFloppyDisk,
  ServerIcon: PhHardDrives,
  ShareIcon: PhShareNetwork,
  SparkleIcon: PhSparkle,
  StarIcon: PhStar,
  TemplateIcon: PhLayout,
  TrashIcon: PhTrash,
};

// Required props for our icons that render nothing without them.
const CURRENT_PROPS: Record<string, Record<string, unknown>> = {
  DrawerStateIcon: { state: "half" },
};

const WEIGHTS = ["light", "regular", "bold"] as const;

const rows = Object.entries(current)
  .map(([path, mod]) => {
    const name = path.replace(/^\.\/(.*)\.vue$/, "$1");
    return {
      name,
      current: mod.default,
      currentProps: CURRENT_PROPS[name] ?? {},
      phosphor: MAP[name],
    };
  })
  .filter((r) => r.phosphor)
  .sort((a, b) => a.name.localeCompare(b.name));

const meta: Meta = {
  title: "Foundations/Icon set comparison (Phosphor)",
  parameters: {
    docs: {
      description: {
        component:
          "Experiment: our custom icons next to the closest Phosphor equivalents (`@phosphor-icons/vue`, MIT). Phosphor *regular* is a 1.5px stroke on a 24px grid, the closest match to our 1.6px. Each icon is shown at its real in-app size (14px) and enlarged (40px). Props that change our icons (caret direction, drawer state, filled star) use their defaults here.",
      },
    },
  },
};

export default meta;
type Story = StoryObj;

export const SideBySide: Story = {
  render: () => ({
    setup: () => ({ rows, WEIGHTS }),
    template: `
      <table data-testid="icon-comparison" style="border-collapse: collapse; width: 100%; color: var(--color-text); font-size: 12px;">
        <thead>
          <tr style="color: var(--color-text-secondary); text-align: center;">
            <th style="text-align: left; padding: 8px;">Icon</th>
            <th style="padding: 8px;">Current</th>
            <th v-for="w in WEIGHTS" :key="w" style="padding: 8px;">Phosphor {{ w }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in rows" :key="r.name" data-testid="comparison-row" style="border-top: 1px solid var(--color-border);">
            <td style="padding: 10px 8px; font-family: var(--font-mono, monospace); color: var(--color-text-secondary);">{{ r.name }}</td>
            <td style="text-align: center; padding: 10px 8px;">
              <span style="display: inline-flex; align-items: center; gap: 16px;">
                <component :is="r.current" v-bind="r.currentProps" />
                <span style="display: inline-flex; transform: scale(2.8); margin: 0 14px;"><component :is="r.current" v-bind="r.currentProps" /></span>
              </span>
            </td>
            <td v-for="w in WEIGHTS" :key="w" style="text-align: center; padding: 10px 8px;">
              <span style="display: inline-flex; align-items: center; gap: 16px;">
                <component :is="r.phosphor" :size="14" :weight="w" />
                <component :is="r.phosphor" :size="40" :weight="w" />
              </span>
            </td>
          </tr>
        </tbody>
      </table>
    `,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const rowEls = await canvas.findAllByTestId("comparison-row");
    await expect(rowEls).toHaveLength(rows.length);
    for (const row of rowEls) {
      // current + 3 Phosphor weights, each at two sizes
      await expect(row.querySelectorAll("svg").length).toBe(8);
    }
  },
};

/** In-context: the same button with our icon and the Phosphor equivalent at the real 14px size. */
export const InButtons: Story = {
  render: () => ({
    setup: () => ({
      rows: rows.filter((r) =>
        ["PlusIcon", "TrashIcon", "DownloadIcon", "SaveIcon", "PencilIcon", "ShareIcon"].includes(
          r.name,
        ),
      ),
    }),
    template: `
      <div style="display: grid; grid-template-columns: auto auto; gap: 12px 32px; justify-content: start; align-items: center;">
        <template v-for="r in rows" :key="r.name">
          <button class="btn btn-sm" style="display: inline-flex; align-items: center; gap: 6px;"><component :is="r.current" v-bind="r.currentProps" /> {{ r.name.replace('Icon', '') }}</button>
          <button class="btn btn-sm" style="display: inline-flex; align-items: center; gap: 6px;"><component :is="r.phosphor" :size="14" /> {{ r.name.replace('Icon', '') }}</button>
        </template>
      </div>
    `,
  }),
};
