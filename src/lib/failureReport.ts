/**
 * Consent-gated reporting of failures that are shown in the UI but are not
 * crashes: updater, credential storage and startup (ADR-0018). Props are fixed
 * enums only — never error messages, paths, URLs or IDs.
 */

import { useSettingsStore } from "../stores/settings";
import { useAnalytics, type AnalyticsProps } from "../composables/useAnalytics";
import { createDedupeLimiter } from "./analyticsProps";

export type FailureEvent = "update_failed" | "credential_error" | "startup_error";

/** Max distinct failure events per session across all failure kinds. */
export const MAX_FAILURE_EVENTS_PER_SESSION = 10;

const shouldSend = createDedupeLimiter(MAX_FAILURE_EVENTS_PER_SESSION);

/** Report a failure once per distinct (event, props) per session. Never throws. */
export function reportFailure(event: FailureEvent, props: AnalyticsProps): void {
  try {
    // Consent first, so opted-out failures never consume the budget.
    if (!useSettingsStore().settings.analytics_enabled) return;
    const names = Object.keys(props).sort((a, b) => a.localeCompare(b));
    const pairs = names.map((n) => n + "=" + String(props[n]));
    const key = event + "|" + pairs.join("&");
    if (!shouldSend(key)) return;
    void useAnalytics()
      .track(event, props)
      .catch(() => {});
  } catch {
    // Reporting must never break the caller.
  }
}
