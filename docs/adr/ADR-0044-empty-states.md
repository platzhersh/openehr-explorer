# ADR-0044: Empty States by Cause

**Date:** 2026-12-27
**Status:** Accepted
**Deciders:** Development Team
**Related:** ADR-0028 (Color Contrast Gate), ADR-0040 (App-Wide Tooltip)

## Context

Each view wrote its own empty state. Some offered no way forward, an empty EHR list showed nothing at all, and failed loads were styled like "nothing here".

## Decision

1. **One component, `EmptyState.vue`.** Its content follows the cause:

   | Cause | Content | Button |
   |---|---|---|
   | Nothing created yet | Title, one line on what you get | Create |
   | Setup missing | What is missing | Go and fix it |
   | No search or filter match | Title | Clear |
   | Nothing selected, or nothing to report | One quiet line | None |

2. **A failed load is not an empty state.** It uses the error style, with Retry.
3. **One filled primary button per view.** The header's "New EHR" turns into a plain button while the view's empty state has its own action.
4. **`FirstSteps.vue`** shows server → EHR → template → composition on the Overview (while the server has no compositions) and in the EHR Browser (while it has no EHRs), because a composition depends on the other three.
5. A faded preview of the future content was rejected: it reads as a loading skeleton.

## Consequences

- New views pick a row of the table instead of styling their own block.
- "New composition" opens the command palette's template picker, keeping the EHR it was started from.
