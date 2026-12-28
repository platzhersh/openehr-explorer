# ADR-0035: Run Stories as Browser Tests with `@storybook/addon-vitest`

**Date:** 2026-12-03
**Status:** Accepted
**Deciders:** Development Team
**Related:** OEH-36 (Linear), ADR-0021 (Storybook), ADR-0028 (Color Contrast Gate)

## Context

ADR-0021 deferred `@storybook/addon-vitest`. Since then ~35 stories have grown `play` functions with assertions (keyboard toggles, paging, copy feedback). Today nothing in CI fails when one of them breaks:

- `npm run test` only runs node-environment unit tests.
- `npm run test:a11y` (ADR-0028) does load every story and waits for its play function, but it only scans contrast. A throwing play function is deliberately a **warning**, because the script's job is axe, not behaviour.

So the assertions only run when someone opens Storybook by hand.

## Evaluation

A spike on `@storybook/addon-vitest` 10.6.6, `@vitest/browser-playwright` 5.1.2 and `vitest` 5.1.2 (all pinned) ran all 64 story files in Chromium.

- It works with the existing `.storybook/preview.ts` (router, CSS, overrides) via `setProjectAnnotations`, and with the Vue plugin's `mb-` custom-element setting.
- It found a real bug on the first run: the `CopyButton` `ClickToCopy` play function asserted the "Copied" label synchronously, but the component sets it only after `await navigator.clipboard.writeText()`. It passed in the Storybook UI by timing. The assertion now retries.
- Website stories need `website/node_modules` installed (same requirement `build-storybook` already has in CI).
- Clipboard stories need the `clipboard-read`/`clipboard-write` browser permissions in headless Chromium.
- The medblocks-ui stories load a script from a CDN (ADR-0008) and time out where that CDN is unreachable. CI has network access, as the contrast gate already relies on.

## Decision

1. **Adopt it.** Add `@storybook/addon-vitest`, `@vitest/browser` and `@vitest/browser-playwright` as pinned dev dependencies and register the addon in `.storybook/main.ts`.
2. **Multi-project `vitest.config.ts`:** a `unit` project (node, as before) and a `storybook` project (real Chromium, every story). Project annotations come from `.storybook/preview.ts` and the registered addons; since Storybook 11 the plugin applies them itself, so no setup file calls `setProjectAnnotations` (it throws `SB_ADDON_VITEST_0002`).
3. **Keep `npm run test` fast and unit-only** (`vitest run --project=unit`). Stories run with `npm run test:stories`.
4. **CI:** the frontend job runs `npm run test:stories` after the unit tests. It reuses the Playwright Chromium the job already installs, so no new browser caching is needed. It is a **blocking** step.
5. **Local runs** can point at an existing browser with `CHROMIUM_PATH`.
6. **a11y stays at `test: "todo"`** in `.storybook/preview.ts`. Flipping it to `"error"` would turn every existing violation of every axe rule into a failing story. Contrast is already gated by ADR-0028. Enabling more rules is a separate triage task.

## Consequences

- Broken interaction assertions now fail CI instead of going unnoticed.
- The frontend CI job gets longer (about a minute locally for 64 story files).
- Stories become tests: they must be deterministic. Assertions on async UI must use `findBy*` / `waitFor`, not synchronous checks.
- Stories that need the network (medblocks-ui CDN) make the job depend on that CDN, as `test:a11y` already does.
- `test:a11y` and `test:stories` both render every story. They could be merged later (axe through the addon instead of a custom script) but that is out of scope here.
