# ADR-0036: Browser-Only Web Demo at `/try`

**Date:** 2026-12-10
**Status:** Accepted
**Deciders:** Development Team
**Related:** OEH-182 (Linear), ADR-0021 (Storybook), ADR-0024 (Astro website)

## Context

Visitors who see a shared screenshot or query link can't try Explorer without installing it. Connecting a browser to the visitor's own CDR is not an option: most CDRs block cross-origin requests (CORS), and proxying through a server would break the local-first principle.

## Decision

1. **Same app, web build.** `VITE_TARGET=web` (`npm run build:web`) builds the existing Vue app with base `/try/` into `dist-web/`. `IS_DEMO` (`src/lib/demo.ts`) is a build-time constant, so demo-only code is tree-shaken from the desktop build.
2. **Mock the Tauri boundary.** `src/lib/demo-ipc.ts` installs `mockIPC` before the app mounts, as Storybook does. Commands read from one synthetic dataset, `src/lib/demo-fixtures.ts` (EHRs with EHR_STATUS/DIRECTORY, two templates with OPT and Web Template, compositions with version history and contributions, recorded AQL results). `storybook-fixtures.ts` re-exports from it, so stories and demo share data.
3. **Read-only, no network.** Write commands and desktop features (server profiles, keychain, file dialogs, updater, terminology servers) throw a clear "not available in the web demo" error; the corresponding nav items are hidden. The build strips the CDN script/link tags from `index.html`, and analytics are not sent. Routing uses hash history so static hosting needs no fallback.
4. **AQL is replayed, not evaluated.** The query text is normalised and matched against the recorded examples; anything else shows a friendly message.
5. **CI gate.** `src/lib/demo-ipc.test.ts` scans the source for `invoke("…")` and fails unless each command has a mock (`DEMO_COMMANDS`) or is listed in `DESKTOP_ONLY_COMMANDS`. CI also runs `npm run build:web`.
6. **Hosting.** The Pages workflow builds the demo and copies it to `website/dist/try`, served by GitHub Pages next to the Astro site.

## Consequences

- New `invoke()` commands need a demo decision in the same PR (the test says so).
- A live sandbox CDR behind the demo is out of scope; revisit if the demo shows real interest.
- `/q#…` shared-query links (OEH-176) can later open a query inside `/try`.
