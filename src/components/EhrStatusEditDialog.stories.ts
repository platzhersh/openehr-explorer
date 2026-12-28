import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { expect, fn, userEvent, waitFor, within } from "storybook/test";
import { createPinia, setActivePinia } from "pinia";
import { onUnmounted } from "vue";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import EhrStatusEditDialog from "./EhrStatusEditDialog.vue";
import { useServerStore } from "../stores/server";

const meta: Meta<typeof EhrStatusEditDialog> = {
  title: "Components/EhrStatusEditDialog",
  component: EhrStatusEditDialog,
  tags: ["autodocs"],
  args: {
    open: true,
    ehrId: "7d44b66e-6453-4f45-8d51-3fe1b2c5a0d4",
    isQueryable: true,
    isModifiable: false,
    subjectNamespace: "ch.ahv",
    subjectId: "756.1234.5678.97",
  },
  parameters: { layout: "fullscreen" },
  // The dialog reads the server and EHR stores: give it a fresh Pinia with an active server.
  decorators: [
    () => ({
      setup() {
        setActivePinia(createPinia());
        onUnmounted(() => clearMocks());
        useServerStore().activeServerId = "story-server";
        return {};
      },
      template: "<story />",
    }),
  ],
};

export default meta;
type Story = StoryObj<typeof EhrStatusEditDialog>;

/** Starts from the EHR's current flags and subject. */
export const PrefilledFromCurrentStatus: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByLabelText("Is Queryable")).toBeChecked();
    await expect(canvas.getByLabelText("Is Modifiable")).not.toBeChecked();
    await expect(canvas.getByLabelText("Namespace")).toHaveValue("ch.ahv");
    await expect(canvas.getByLabelText("External ID")).toHaveValue("756.1234.5678.97");
  },
};

/** The backend ignores a half-filled subject, so the form refuses it. */
export const RejectsHalfFilledSubject: Story = {
  args: { subjectNamespace: null, subjectId: null },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText("Namespace"), "ch.ahv");
    await userEvent.click(canvas.getByRole("button", { name: "Save" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent(
      /both a namespace and an external ID/,
    );
  },
};

/** Sends the edited flags and subject for the right EHR, then reports `saved`. */
export const SavesTheChanges: Story = {
  args: { onSaved: fn(), subjectNamespace: null, subjectId: null },
  play: async ({ canvasElement, args }) => {
    const calls: { cmd: string; payload: unknown }[] = [];
    mockIPC((cmd, payload) => {
      calls.push({ cmd, payload });
      return "EHR status updated successfully";
    });
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByLabelText("Is Modifiable"));
    await userEvent.type(canvas.getByLabelText("Namespace"), "ch.ahv");
    await userEvent.type(canvas.getByLabelText("External ID"), "756.1");
    await userEvent.click(canvas.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(args.onSaved).toHaveBeenCalled());
    expect(calls.find((c) => c.cmd === "update_ehr_status")?.payload).toEqual({
      serverId: "story-server",
      ehrId: "7d44b66e-6453-4f45-8d51-3fe1b2c5a0d4",
      request: {
        is_queryable: true,
        is_modifiable: true,
        subject_namespace: "ch.ahv",
        subject_id: "756.1",
      },
    });
  },
};
