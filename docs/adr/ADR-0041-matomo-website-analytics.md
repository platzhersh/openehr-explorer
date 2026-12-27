# ADR-0041: Cookieless Matomo Analytics for the Website

**Date:** 2026-12-26
**Status:** Proposed
**Deciders:** Development Team
**Related:** OEH-200 (Linear), ADR-0018 (Aptabase in the app), ADR-0024 (Astro/Vue marketing site), ADR-0037 (shareable query links), ADR-0038 (download counting)

## Context

Nothing measured which pages, referrers or campaigns lead to installs, and downloads served from the `/downloads/` path on `openehr-explorer.dev` are not counted anywhere (ADR-0038, known gaps).

The website also handles shared content. `open.html` receives queries and server URLs in its query string, and `q.html` receives a query after `#`. We tell users that shared queries are not sent to a server.

## Decision

1. **Matomo Cloud,** as a second site in the account that already serves bjj-video-analyzer.com. Aptabase stays for the app.
2. **Shared content never reaches Matomo.** Page URLs are rebuilt from an allowlist (path, `src`, campaign labels), referrers lose their query, and events send fixed labels, plus the link's `src` label on "Open in app". `src` and the campaign values are the only free text: whoever writes the link chooses them, and they are sent only if they are 1 to 64 characters of letters, digits, `.`, `_` or `-`. That rules out a query or a URL, but not a single word or a host name put there on purpose. The rules live in `website/src/lib/analytics.ts`, are unit tested, and are checked in a real browser by `scripts/e2e-website-analytics.mjs`.
3. **No Matomo script.** `analytics.ts` posts page views and events to the [Tracking HTTP API](https://developer.matomo.org/api-reference/tracking-api) itself, so every field sent is listed in this repo.
4. **No cookies.** Do Not Track, Global Privacy Control and an opt-out button on the privacy page are respected. The opt-out also excludes maintainers' own visits.
5. **Live host only.** Local, preview and fork builds send nothing.
6. **Host and site id are build-time config,** from the repository variables `MATOMO_HOST` and `MATOMO_SITE_ID`. They are not secrets, because every visitor's browser sends them, and the tracking API needs no token. A build without them tracks nothing.

## Alternatives Considered

- **Matomo's `matomo.js` tracker.** It would run with full DOM access on the pages that show a shared query. Plugins enabled in the Matomo UI change what it collects, so no test here could prove the rule above. Rejected.
- **Matomo Tag Manager.** Its default page view reports the raw URL, and its rules live outside the repo, where no test or review covers them. Rejected.
- **`vue-matomo`.** Made for a single Vue app. This site is static Astro pages with separate Vue islands, so there is no app to install the plugin into. Rejected.
- **Matomo's automatic link tracking.** Reports full link targets, including `openehr-explorer://` links with the query. Rejected.
- **GoatCounter.** Simpler, but doesn't easily tie an install click to the source of the visit. Rejected.

## Consequences

- Install clicks on hosted Windows downloads are now visible, which narrows the gap in ADR-0038.
- Visitors who opt out or block trackers are missing, so read the numbers as trends.
- No time-on-page, screen size or other data that only `matomo.js` collects.
- Matomo groups page views into visits from the IP address and browser headers. **Open:** whether this needs consent in the countries we care about.
- Cookieless counting and no script don't cover IP anonymisation: that is a setting in Matomo (Administration → Privacy → Anonymise data) and must stay on.
- A new URL parameter is dropped until it is added to the allowlist.
