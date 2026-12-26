# ADR-0041: Cookieless Matomo Analytics for the Website

**Date:** 2026-12-26
**Status:** Proposed
**Deciders:** Development Team
**Related:** OEH-200 (Linear), ADR-0018 (Aptabase in the app), ADR-0024 (Astro/Vue marketing site), ADR-0037 (shareable query links), ADR-0038 (download counting)

## Context

Nothing measured which pages, referrers or campaigns lead to installs, and downloads served from `openehr-explorer.dev/downloads/` are not counted anywhere (ADR-0038, known gaps).

The website also handles shared content. `open.html` receives queries and server URLs in its query string, and `q.html` receives a query after `#`. We tell users that shared queries are not sent to a server.

## Decision

1. **Matomo Cloud, site 2,** in the account that already serves bjj-video-analyzer.com. Aptabase stays for the app.
2. **Shared content never reaches Matomo.** Page URLs are rebuilt from an allowlist (path, `src`, campaign labels), referrers lose their query, and events send fixed labels only. The rules live in `website/src/lib/analytics.ts` and are unit tested.
3. **No cookies.** Do Not Track, Global Privacy Control and an opt-out button on the privacy page are respected. The opt-out also excludes maintainers' own visits.
4. **Live host only.** Local, preview and fork builds send nothing.

## Alternatives Considered

- **Matomo Tag Manager.** Its default page view reports the raw URL, and its rules live outside the repo, where no test or review covers them. Rejected.
- **`vue-matomo`.** Made for a single Vue app. This site is static Astro pages with separate Vue islands, so there is no app to install the plugin into. Rejected.
- **Matomo's automatic link tracking.** Reports full link targets, including `openehr-explorer://` links with the query. Rejected.
- **GoatCounter.** Simpler, but doesn't easily tie an install click to the source of the visit. Rejected.

## Consequences

- Install clicks on hosted Windows downloads are now visible, which narrows the gap in ADR-0038.
- Visitors who opt out or block trackers are missing, so read the numbers as trends.
- Matomo still groups page views with a short-lived identifier derived from browser information. **Open:** whether this needs consent in the countries we care about. `disableBrowserFeatureDetection` removes the identifier but also the link between a visit's source and its install click.
- A new URL parameter is dropped until it is added to the allowlist.
