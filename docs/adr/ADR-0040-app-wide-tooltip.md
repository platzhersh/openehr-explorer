# ADR-0040: One App-Wide Tooltip

**Date:** 2026-12-19
**Status:** Accepted
**Deciders:** Development Team
**Related:** ADR-0028 (Color Contrast Gate), ADR-0039 (Keyboard Navigation Model)

## Context

Tooltips came from four unrelated mechanisms: the native `title` attribute (OS-styled, slow, uncontrollable), a `[data-tooltip]` CSS `::after` chip, a JS "rail tip" for the collapsed sidebar, and a hand-written CSS chip inside each icon button (Copy, Refresh, Edit, Delete) and the EHR activity bars. They looked different, each needed its own overrides to avoid overflowing at a view's right edge (which produced stray horizontal scrollbars, since hidden absolute-positioned chips still count as scrollable overflow), and most clickable elements had no explanation at all.

## Decision

1. **One component, `AppTooltip.vue`**, mounted once in `App.vue`. It listens at the document for pointer hover and keyboard focus (`:focus-visible`) on any element with `data-tooltip`.
2. **Declarative attributes** — `data-tooltip` (label), `data-tooltip-desc` (where it leads / what happens), `data-tooltip-keys` (`Mod+K`; `Mod` renders as ⌘ or Ctrl) and `data-tooltip-placement` (`top|bottom|left|right`, default `bottom`).
3. **Delay.** 500 ms before the first tooltip; once one has been shown, neighbouring controls show theirs after 80 ms for 400 ms. Hidden on click, scroll, Escape, blur and resize. Touch is ignored.
4. **Never cut off, never causes scrollbars.** The bubble is `position: fixed` (adds no scrollable overflow anywhere), has `max-width: min(320px, 100vw − 16px)` and wraps, is measured after render, flipped to the opposite side if it does not fit and clamped to 8 px inside the window (`computeTooltipPosition`, unit-tested). Only while a modal `<dialog>` is open is it promoted to the top layer (Popover API) so it shows above the dialog; using the top layer for every tooltip changed the macOS title bar colour while a tooltip was visible.
5. **Native `title` is banned** on HTML elements. As a safety net the component swallows any `title` it meets and shows it as a styled tooltip; `tooltip-usage.test.ts` fails the build on a native `title` or a component-local tooltip CSS chip.
6. **Accessibility.** Tooltips are additive: icon-only controls keep their `aria-label`. When a tooltip carries a description or shortcut, `aria-describedby` points at it while shown. Tooltip text on the target is observed, so state changes ("Copy" → "Copied!") update a visible tooltip; `showTooltipNow(el)` skips the delay for such confirmations.

## Consequences

- Every new clickable element should get a tooltip (see CLAUDE.md); nav items and dashboard tiles show where they lead and the shortcut.
- Disabled form controls do not fire pointer events in some WebViews, so their tooltip may not appear there; put the hint on a wrapper if it must.
- Stories get the tooltip via a global decorator in `.storybook/preview.ts`.
