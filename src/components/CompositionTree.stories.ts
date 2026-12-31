import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { onUnmounted } from "vue";
import { expect, userEvent, waitFor, within } from "storybook/test";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { SAMPLE_COMPOSITION } from "../lib/storybook-fixtures";
import CompositionTree from "./CompositionTree.vue";

const meta: Meta<typeof CompositionTree> = {
  title: "Components/CompositionTree",
  component: CompositionTree,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Walks a raw composition JSON structure (canonical FHIR-style openEHR RM JSON) into a collapsible tree, resolving labels from a Web Template when provided. The one Tauri call it can make (`lookup_code`, for external terminology hover lookups) degrades gracefully to no-op outside a Tauri runtime, so it renders safely here.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof CompositionTree>;

export const Default: Story = {
  args: {
    data: SAMPLE_COMPOSITION,
    webTemplate: null,
  },
};

export const WithHighlightedPath: Story = {
  args: {
    data: SAMPLE_COMPOSITION,
    webTemplate: null,
    highlightedPath: "/data/events[0]/data/items[0]",
  },
};

export const FilteredBySearch: Story = {
  args: {
    data: SAMPLE_COMPOSITION,
    webTemplate: null,
    searchQuery: "diastolic",
  },
};

/** An empty object still yields a single root node (`buildTree` only treats null/undefined as "nothing"). */
export const EmptyObject: Story = {
  args: {
    data: {},
    webTemplate: null,
  },
};

export const TogglesAreKeyboardAccessible: Story = {
  args: {
    data: SAMPLE_COMPOSITION,
    webTemplate: null,
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const toggles = await canvas.findAllByRole("button", { name: /^(Expand|Collapse) /i });
    await expect(toggles.length).toBeGreaterThan(1);
    const toggle = toggles[0]!;
    const before = toggle.getAttribute("aria-expanded");
    toggle.focus();
    await userEvent.keyboard("{Enter}");
    await expect(toggle).toHaveAttribute("aria-expanded", before === "true" ? "false" : "true");
  },
};

/** Tree keyboard model: the whole tree is one Tab stop and arrows move between branches. */
export const ArrowKeyNavigation: Story = {
  args: {
    data: SAMPLE_COMPOSITION,
    webTemplate: null,
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const toggles = await canvas.findAllByRole("button", { name: /^(Expand|Collapse) /i });
    await expect(toggles.length).toBeGreaterThan(2);
    await expect(toggles.filter((t) => t.tabIndex === 0)).toEqual([toggles[0]]);

    toggles[0]!.focus();
    await userEvent.keyboard("{ArrowDown}");
    await expect(toggles[1]).toHaveFocus();
    await expect(toggles.filter((t) => t.tabIndex === 0)).toEqual([toggles[1]]);
    await userEvent.keyboard("{ArrowUp}");
    await expect(toggles[0]).toHaveFocus();

    await userEvent.keyboard("{End}");
    await expect(toggles[toggles.length - 1]).toHaveFocus();
    await userEvent.keyboard("{Home}");
    await expect(toggles[0]).toHaveFocus();

    // ← on an open top-level branch collapses it; → opens it again.
    const first = toggles[0]!;
    await expect(first).toHaveAttribute("aria-expanded", "true");
    await userEvent.keyboard("{ArrowLeft}");
    await expect(first).toHaveAttribute("aria-expanded", "false");
    await userEvent.keyboard("{ArrowRight}");
    await expect(first).toHaveAttribute("aria-expanded", "true");
  },
};

/** While a search forces branches open, ← can't collapse them, so it steps to the parent instead. */
export const ArrowLeftUnderSearchGoesToParent: Story = {
  args: {
    data: SAMPLE_COMPOSITION,
    webTemplate: null,
    searchQuery: "a",
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const toggles = await canvas.findAllByRole("button", { name: /^(Expand|Collapse) /i });
    const rowOf = (node: Element | null | undefined) =>
      node?.querySelector<HTMLElement>("[data-tree-row]") ?? null;
    const parentNodeOf = (row: HTMLElement) =>
      row.closest("[data-tree-node]")?.parentElement?.closest("[data-tree-node]");
    const child = toggles.find((t) => parentNodeOf(t));
    if (!child) throw new Error("expected a nested branch");
    const parent = rowOf(parentNodeOf(child));
    if (!parent) throw new Error("expected a parent row");

    await expect(child).toHaveAttribute("data-tree-locked");
    child.focus();
    await userEvent.keyboard("{ArrowLeft}");
    await expect(parent).toHaveFocus();
    // The branch itself was not collapsed.
    await expect(child).toHaveAttribute("aria-expanded", "true");
  },
};

/** Hovering an externally coded value asks the terminology server; a failure is explained, not silent. */
export const TermLookupFailed: Story = {
  args: {
    data: SAMPLE_COMPOSITION,
    webTemplate: null,
    serverId: "story-server",
    // The coded value sits in a branch that is collapsed by default; a match expands it.
    searchQuery: "Standing",
  },
  render: (args) => ({
    components: { CompositionTree },
    setup() {
      mockIPC((cmd) => {
        if (cmd === "lookup_code") {
          throw new Error(
            "Terminology server returned HTTP 422 for `LNC205`: CodeSystem not found",
          );
        }
        return null;
      });
      onUnmounted(() => clearMocks());
      return { args };
    },
    template: `<CompositionTree v-bind="args" />`,
  }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const value = await canvas.findByText("Standing");
    await userEvent.hover(value);
    const hint = await canvas.findByText("term not resolved");
    await expect(hint).toBeVisible();
    await waitFor(() =>
      expect(hint).toHaveAttribute(
        "data-tooltip-desc",
        expect.stringContaining("CodeSystem not found"),
      ),
    );
  },
};
