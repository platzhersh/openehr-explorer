import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import DirectoryTree from "./DirectoryTree.vue";

const meta: Meta<typeof DirectoryTree> = {
  title: "Components/DirectoryTree",
  component: DirectoryTree,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Renders an openEHR DIRECTORY resource — a FOLDER tree where each folder has nested folders and items (OBJECT_REFs, almost always pointing at COMPOSITIONs). Recurses into itself for subfolders.",
      },
    },
  },
  args: {
    depth: 0,
    "onOpen-item": fn(),
  },
};

export default meta;
type Story = StoryObj<typeof DirectoryTree>;

export const Empty: Story = {
  args: {
    folder: { name: { value: "Root" }, items: [], folders: [] },
  },
};

export const WithCompositions: Story = {
  args: {
    folder: {
      name: { value: "Encounters" },
      items: [
        {
          id: { value: "8f3c1e2a-1234-4a5b-8c9d-1234567890ab" },
          type: "COMPOSITION",
          namespace: "local",
        },
        {
          id: { value: "a1b2c3d4-5678-4a5b-8c9d-0987654321ba" },
          type: "COMPOSITION",
          namespace: "local",
        },
      ],
      folders: [],
    },
  },
};

/** Items show the composition's name and date; a ref to an unknown one keeps its ID. */
export const NamedCompositions: Story = {
  args: {
    ...WithCompositions.args,
    compositions: [
      {
        uid: "8f3c1e2a-1234-4a5b-8c9d-1234567890ab::local::2",
        template_id: "vital_signs.v1",
        name: "Vital signs",
        composer: null,
        time_committed: "2026-08-19T10:05:00Z",
      },
    ],
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText("Vital signs")).toBeVisible();
    await expect(canvas.getByText("a1b2c3d4-5678-4a5b-8c9d-0987654321ba")).toBeVisible();
  },
};

export const NestedFolders: Story = {
  args: {
    folder: {
      name: { value: "Patient Records" },
      items: [],
      folders: [
        {
          uid: { value: "folder-2026" },
          name: { value: "2026" },
          items: [{ id: { value: "e5f6a7b8-1234-4a5b-8c9d-1234567890ab" }, type: "COMPOSITION" }],
          folders: [
            {
              uid: { value: "folder-2026-08" },
              name: { value: "August" },
              items: [],
              folders: [],
            },
          ],
        },
      ],
    },
  },
};

export const RowExposesExpandedState: Story = {
  args: {
    folder: {
      name: { value: "Encounters" },
      items: [],
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const row = await canvas.findByRole("button", { name: /encounters/i });
    const before = row.getAttribute("aria-expanded");
    await expect(before === "true" || before === "false").toBe(true);
    await userEvent.click(row);
    await expect(row).toHaveAttribute("aria-expanded", before === "true" ? "false" : "true");
  },
};

/** Tree keyboard model: one Tab stop, arrows move between folders and composition items. */
export const ArrowKeyNavigation: Story = {
  args: NestedFolders.args,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const records = await canvas.findByRole("button", { name: /patient records/i });
    const year = canvas.getByRole("button", { name: /2026/ });
    const august = canvas.getByRole("button", { name: /august/i });
    const composition = canvasElement.querySelector<HTMLElement>(
      '[data-tooltip="Open composition"]',
    )!;

    const rows = [records, year, august, composition];
    await expect(rows.filter((r) => r.tabIndex === 0)).toEqual([records]);

    records.focus();
    await userEvent.keyboard("{ArrowDown}");
    await expect(year).toHaveFocus();
    // Open folder: → steps into the first child (August).
    await userEvent.keyboard("{ArrowRight}");
    await expect(august).toHaveFocus();
    // Collapsed folder: → expands it, ← collapses it again, ← again goes to the parent.
    await userEvent.keyboard("{ArrowRight}");
    await expect(august).toHaveAttribute("aria-expanded", "true");
    await userEvent.keyboard("{ArrowLeft}");
    await expect(august).toHaveAttribute("aria-expanded", "false");
    await userEvent.keyboard("{ArrowLeft}");
    await expect(year).toHaveFocus();

    await userEvent.keyboard("{End}");
    await expect(composition).toHaveFocus();
    await userEvent.keyboard("{Home}");
    await expect(records).toHaveFocus();
  },
};
