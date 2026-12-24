# ADR-0039: Keyboard Navigation Model

**Date:** 2026-12-19
**Status:** Accepted
**Deciders:** Development Team
**Related:** PRD-0015 (Global Keyboard Shortcuts), ADR-0028 (Color Contrast Gate), ADR-0035 (Story Tests), OEH-196

## Context

PRD-0015 gave the app global shortcuts (`Ctrl/Cmd+1–6`, `+K`, `+B`, `+Shift+I`) and a command palette, but moving *within* a screen was still mouse-first:

- Focus was often invisible: only a few components styled `:focus-visible`, and about eight rules set `outline: none`.
- Every screen began with a Tab through the whole sidebar.
- Eight modals were plain `div` overlays with no focus trap and no focus restore (only `ConfirmDialog` and the native `<dialog>` modals had them).
- The composition, JSON and directory trees cost one Tab press per row, and the long EHR, template and saved-query lists one or more per row.
- Shortcuts could only be discovered from the website.

## Decision

1. **One focus ring.** A zero-specificity `:where(...):focus-visible` rule in `shared-utilities.css` draws a 2px `--color-primary` outline on every interactive element. Components must not remove an outline without replacing it (a `:has(:focus-visible)` ring on a wrapper is fine). Zero specificity lets a component's own `:focus-visible` style win.
2. **Skip link.** `App.vue` renders a "Skip to main content" link that focuses `<main id="main-content" tabindex="-1">`. It is a button-like handler, not an `href="#…"`, so it doesn't fight the router.
3. **Modals trap focus.** Native modal `<dialog>` + `useModalDialog` stays the preferred pattern. Overlay-`div` modals use `useFocusTrap`: focus moves in on open (`[data-autofocus]`, else the first field, else the first control), Tab wraps, and focus returns to the opener. The inner box is an inline `<dialog open aria-modal="true">` (or `role="alertdialog"` for destructive confirmations, whose safe button carries `data-autofocus`). Overlays close with `@click.self`, never `@click.stop` on the box. A shared `dialog.dialog:not(:modal)` reset keeps those inline dialogs looking like the old `div`s; `:not(:modal)` is required because an author `position` would override the user agent's `position: fixed` on `showModal()` dialogs.
4. **Trees use arrows and one tab stop** (`useTreeKeyboard`). Rows are the existing `aria-expanded` buttons, marked `data-tree-row` inside `data-tree-node` wrappers. ↑/↓ move between visible rows, Home/End jump, → expands or steps into the first child, ← collapses or steps to the parent, and the rows share a roving tabindex. It is DOM-driven, so it works across the recursive components without lifting expansion state.
5. **Lists use arrows** (`v-list-keyboard`). ↑/↓/Home/End move between the rows marked `data-list-item`; Tab still reaches every control, so nothing becomes arrow-only.
6. **Shortcuts are discoverable.** `?` (outside text entry and other modals) or the palette command "Keyboard shortcuts" opens `KeyboardShortcutsDialog`, generated from `lib/shortcuts.ts`, which derives the tab shortcuts from `navItems`.

## Consequences

- We did **not** adopt the ARIA `tree` role. `treeitem` is not permitted on `<button>`, and wrapping each row in a `treeitem` would duplicate the disclosure semantics the buttons already carry (`aria-expanded`). Screen readers get a disclosure per row plus the keyboard model above. Revisit if a proper `role="tree"` rewrite is ever justified.
- Leaf rows without a button (plain JSON values, composition leaves) are not focusable, so arrow navigation skips them.
- The saved-query lists are virtualized, so arrows move only within the rendered window.
- The AQL results table is not a keyboard grid yet. Making the scrollable wrapper focusable (axe `scrollable-region-focusable`) and cell-level navigation are follow-ups.
- New UI should reuse these pieces instead of adding ad-hoc `keydown` handlers.
