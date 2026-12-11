import type { Component } from "vue";
import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, within } from "storybook/test";

// Every `*Icon.vue` in this folder, picked up automatically so a new icon
// shows up in the gallery without editing this file.
const modules = import.meta.glob<{ default: Component }>("./*Icon.vue", { eager: true });

// Icons that need props to render. Anything not listed renders with defaults.
const PROPS: Record<string, Record<string, unknown>[]> = {
  DrawerStateIcon: [{ state: "collapsed" }, { state: "half" }, { state: "expanded" }],
  CaretIcon: [{ direction: "right" }, { direction: "down" }],
  StarIcon: [{ filled: false }, { filled: true }],
};

const icons = Object.entries(modules)
  .map(([path, mod]) => ({
    name: path.replace(/^\.\/(.*)\.vue$/, "$1"),
    component: mod.default,
  }))
  .sort((a, b) => a.name.localeCompare(b.name));

const meta: Meta = {
  title: "Foundations/Iconography",
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "All app icons side by side. They are custom inline SVGs (no third-party icon set) in one outline style: 24×24 grid, 1.6px stroke, round caps and joins, `currentColor` for colour, decorative (`aria-hidden`). See the Iconography section of the brand kit.",
      },
    },
  },
};

export default meta;
type Story = StoryObj;

/** Every icon at its native size and enlarged, so the shared stroke style is easy to compare. */
export const Gallery: Story = {
  render: () => ({
    setup: () => ({
      icons: icons.map((i) => ({ ...i, variants: PROPS[i.name] ?? [{}] })),
    }),
    template: `
      <div
        data-testid="icon-gallery"
        style="display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 12px;"
      >
        <figure
          v-for="icon in icons"
          :key="icon.name"
          data-testid="icon-cell"
          style="margin: 0; padding: 16px 12px; display: flex; flex-direction: column; align-items: center; gap: 12px; background: var(--color-surface); border: 1px solid var(--color-border); border-radius: 8px; color: var(--color-text);"
        >
          <div style="display: flex; flex-wrap: wrap; justify-content: center; gap: 12px; align-items: center; min-height: 48px;">
            <span v-for="(props, i) in icon.variants" :key="i" style="display: inline-flex; align-items: center; gap: 12px;">
              <component :is="icon.component" v-bind="props" />
              <span style="display: inline-flex; transform: scale(2.5); transform-origin: center; margin: 0 12px;">
                <component :is="icon.component" v-bind="props" />
              </span>
            </span>
          </div>
          <figcaption style="font-size: 12px; color: var(--color-text-secondary); font-family: var(--font-mono, monospace);">
            {{ icon.name }}
          </figcaption>
        </figure>
      </div>
    `,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const cells = await canvas.findAllByTestId("icon-cell");
    await expect(cells).toHaveLength(icons.length);
    // Every cell must actually render an SVG.
    for (const cell of cells) {
      await expect(cell.querySelector("svg")).not.toBeNull();
    }
  },
};
