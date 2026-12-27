const COMMON = ["en", "de", "fr", "es"];
const names = new Intl.DisplayNames(["en"], { type: "language" });

function languageName(code: string): string {
  try {
    return names.of(code) ?? code;
  } catch {
    // Not a well-formed language tag: show what the server stored.
    return code;
  }
}

/**
 * The common languages and the template's, plus the selected one and the saved
 * composition's, so that switching away from it can be undone.
 */
export function languageOptions(templateLanguages: string[], current: string, saved = "") {
  const codes = new Set([...COMMON, ...templateLanguages, saved, current].filter(Boolean));
  return [...codes].map((code) => ({ code, label: languageName(code) }));
}
