# ADR-0037: Shareable AQL Query Links and Static Web Viewer

**Date:** 2026-12-09
**Status:** Accepted
**Deciders:** Development Team
**Related:** OEH-173, OEH-176 (Linear), ADR-0036 (deep links), ADR-0024 (Astro site)

## Context

People paste AQL into forums, chat and tickets. A link that shows the query to anyone, and opens it in the app for those who have it, turns each paste into an entry point. The site is static (GitHub Pages), so there is no backend to store queries.

## Decision

- **Payload in the URL fragment.** `https://openehr-explorer.dev/q#<payload>`; the fragment is never sent to a server. The payload is `{ q, n?, t? }` (AQL, title, template id) and never holds server URLs, credentials or results.
- **No new dependency.** `src/lib/shareLink.ts` compresses with the platform's `CompressionStream("deflate-raw")` and encodes as base64url (`z.` prefix). Webviews without it fall back to an uncompressed `p.` payload; decoding accepts both. The file has no imports, so the app and the website share it (the site imports it by relative path).
- **Read-only viewer** (`website/src/pages/q.astro`): decodes in the browser, highlights with a small dependency-free tokenizer (`src/lib/aqlHighlight.ts`, since bundling CodeMirror into the static page is disproportionate), and builds text with `textContent` only. "Open in app" uses the `open-query` deep link (ADR-0036) with `src=share`; "Install" goes to the install docs.
- **Limits:** 20 000 characters of AQL; anything malformed shows a plain error.

## Consequences

- Links work for people without the app, are private by construction, and need no hosting beyond the static site.
- The app's editor is a single buffer today, so "Open in app" replaces the editor text rather than opening a new tab.
- Counting viewer visits and install clicks needs a website analytics provider, which the site does not have. That decision is left to the measurement work (OEH-178).
