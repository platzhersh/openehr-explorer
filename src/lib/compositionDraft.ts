// The unsaved state of a new composition, kept in localStorage.

export interface CompositionDraft {
  ehrId: string;
  composerName: string;
  language: string;
  territory: string;
  /** The Time field, only when the user changed it; a new form otherwise uses "now". */
  time: string;
  /** The form's fields as FLAT data. */
  form: Record<string, unknown>;
  savedAt: number;
}

const MAX_AGE_MS = 24 * 60 * 60 * 1000;

/**
 * Keyed by the EHR the form was opened for (empty when opened from a template),
 * not the one picked in the form, so picking one never switches drafts.
 */
export function draftKey(serverId: string, templateId: string, routeEhrId = ""): string {
  return `composition_draft:${JSON.stringify([serverId, templateId, routeEhrId])}`;
}

export function loadDraft(key: string, now = Date.now()): CompositionDraft | null {
  try {
    const draft = JSON.parse(localStorage.getItem(key) ?? "null") as CompositionDraft | null;
    if (!draft || typeof draft.form !== "object" || now - draft.savedAt >= MAX_AGE_MS) {
      return null;
    }
    return draft;
  } catch {
    return null;
  }
}

export function saveDraft(key: string, draft: Omit<CompositionDraft, "savedAt">, now = Date.now()) {
  try {
    localStorage.setItem(key, JSON.stringify({ ...draft, savedAt: now }));
  } catch (e) {
    console.warn("Could not save the composition draft:", e);
  }
}

export function clearDraft(key: string) {
  localStorage.removeItem(key);
}
