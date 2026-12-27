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

/** The common languages, plus the template's and the composition's own. */
export function languageOptions(templateLanguages: string[], current: string) {
  const codes = new Set([...COMMON, ...templateLanguages, current].filter(Boolean));
  return [...codes].map((code) => ({ code, label: languageName(code) }));
}
