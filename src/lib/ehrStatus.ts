export type SubjectInput =
  | { ok: true; namespace?: string; id?: string }
  | { ok: false; message: string };

/**
 * Validates the subject fields of the EHR_STATUS editor. The backend only
 * rewrites the subject when it gets both a namespace and an ID, so a half-filled
 * pair would be dropped without a word; refuse it here instead. Both empty means
 * "keep the current subject" (the editor cannot clear one).
 */
export function validateSubject(namespace: string, id: string): SubjectInput {
  const ns = namespace.trim();
  const sid = id.trim();
  if (!ns && !sid) return { ok: true };
  if (!ns || !sid) {
    return {
      ok: false,
      message:
        "Enter both a namespace and an external ID, or leave both empty to keep the subject.",
    };
  }
  return { ok: true, namespace: ns, id: sid };
}
