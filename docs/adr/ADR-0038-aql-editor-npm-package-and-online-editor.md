# ADR-0038: AQL Editor as an npm Package and Online Editor

**Date:** 2026-12-11
**Status:** Accepted
**Deciders:** Development Team
**Related:** ADR-0012 (CodeMirror for the AQL editor), ADR-0024 (Astro site), ADR-0036 (deep links), ADR-0037 (shareable query links)

## Context

The AQL editor (highlighting, alias/path completion, formatter) is useful beyond the app: other openEHR tools
need an AQL input, and people who have not installed the app have nowhere to try it. The site on GitHub Pages
already links into the app (ADR-0036) and shows shared queries read-only (ADR-0037), so an editable page with an
"Open in openEHR Explorer" button is the natural next entry point.

## Decision

- **Package `openehr-aql-editor`** in `packages/aql-editor` (versioned independently, tags `aql-editor-vX.Y.Z`,
  published by `aql-editor-publish.yml` with npm provenance). It is framework-free: `createAqlEditor(parent,
  options)` plus the CodeMirror pieces. The name is unscoped because the unscoped name was free and a scope would
  need an npm organisation.
- **One implementation.** The code stays in `src/lib/aql`. The framework-free extension set and theme moved out of
  the Vue composable into `src/lib/aql/editorExtensions.ts`; `useCodeMirror` and the package both use it. The
  package build (Vite library mode) bundles that source into `dist/index.js` and keeps `@codemirror/*` external;
  declarations come from `tsc`. There is no npm workspace: a workspace would change the app's install and
  lockfile for no gain, and the package only needs the root dependencies to build.
- **Theme via CSS variables with fallbacks.** The theme reads `--color-*` (the app's tokens) with the app's dark
  palette as fallback, so the app is unchanged and the package looks right without `tokens.css`.
- **Online editor at `/editor.html`** (`website/src/pages/editor.astro`). It consumes the package through a
  `file:` dependency, so the site exercises the published surface. It formats, copies the query or a share link
  (ADR-0037 format, so `/q` and the editor both read it), accepts Web Templates from local files for path
  completion (parsed in the browser, never uploaded), and keeps a draft in `localStorage`.
- **"Open in openEHR Explorer"** is an `openehr-explorer://open-query` link with `src=editor`, built by the same
  `buildOpenQueryLink` as the share viewer. The app still asks before it replaces the editor text and never runs the
  query. A custom scheme cannot detect a missing app, so an install link sits next to the button.
- **CI.** `pages.yml` builds the package (root `npm ci` + `npm run build:aql-editor`) before the site and also
  triggers on changes to the shared sources. `ci.yml` builds the package and runs `npm pack --dry-run`.

## Consequences

- The app and the package cannot drift, and the package costs about 18 kB (gzip 6 kB) on top of CodeMirror.
- The site build now depends on the root `node_modules`; `pages.yml` is slower by one root install.
- The package's public API (`createAqlEditor`, the exports in its README) becomes a compatibility surface; changes
  to `src/lib/aql` that alter it need a package version bump.
- The online editor cannot run queries: browsers cannot call most CDRs (CORS, mixed content, credentials), and
  that is what the app is for.
- Publishing needs an `NPM_TOKEN` repository secret and a first manual decision to claim the name.
