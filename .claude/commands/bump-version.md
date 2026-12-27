---
description: Bump the project version across all manifest files, lockfiles, and landing page
argument-hint: <new-version> (e.g. 0.5.0)
---

Bump the project version to `$1`.

## Step 1: Version bump

Update the version string in all of the following files (these are the exact files touched by prior version bump commits such as `287322b` for 0.3.0 and `48ad2f9` for 0.4.0):

1. `package.json` — top-level `"version"` field
2. `package-lock.json` — top-level `"version"` and `packages[""].version`
3. `src-tauri/Cargo.toml` — `[package]` → `version`
4. `src-tauri/Cargo.lock` — the `[[package]]` entry for `name = "openehr-explorer"`
5. `src-tauri/tauri.conf.json` — top-level `"version"`
6. `website/src/pages/index.astro` — the `version-badge` paragraph (e.g. `v0.4.0 &middot; macOS …`) **and** the JSON-LD `"softwareVersion"` field in the page's structured data (two separate spots in the same file)
7. `website/src/pages/docs.astro` — the Debian/AppImage install snippets (`openEHR.Explorer_<version>_amd64.deb`/`.AppImage`)
8. `src-tauri/linux/dev.openehr_explorer.Explorer.metainfo.xml` — the screenshot URL is pinned to the release tag (`.../openehr-explorer/v<version>/website/public/assets/screenshots/01-ehr-browser.webp`); replace `v<old-version>` with `v$1`. The release tag is created later by the maintainer (never by this command), so the URL resolves only once the release is tagged; it ships inside the AppImage and is what AppImageHub shows as the listing screenshot.

Rules:
- Only replace the current version with `$1`. Do NOT touch historical version references in `docs/prd/` or `docs/adr/` (these are intentional historical records).
- Do not touch the `#changelog` section of `website/src/pages/docs.astro` here — that's Step 2, and lands in a separate commit.
- After editing, run `git diff --stat` and confirm exactly 8 files changed: the 7 files of commit `287322b` plus the metainfo file.
- Commit the changes with this message:

  ```
  chore: bump version to $1

  Update manifest versions, lockfiles, install docs, and landing page
  version badge in preparation for the $1 release.
  ```

- Do NOT push yet; Step 7 pushes everything once. Never create or push a git tag.

## Step 2: Changelog entry

Add a new changelog entry for `$1` in `website/src/pages/docs.astro`:

1. Find the previous tag: `git describe --tags --abbrev=0` (before the tag for `$1` is created).
2. Review what changed since that tag: `git log <previous-tag>..HEAD --oneline -- . ':!gpui-explorer'` (the `gpui-explorer/` experiment is excluded on purpose: never mention it or its commits in the changelog, What's New or any other release notes). Read the underlying commits/PRs as needed to understand user-facing impact — don't just paraphrase commit subjects.
3. Add a new `<h3 id="v<major>-<minor>-<patch>">v$1 — <short theme>` block (the id is the version with dots replaced by dashes, e.g. `v0-10-1`, so each entry is linkable) as the **first** entry under `<section id="changelog">` in `website/src/pages/docs.astro` (above the current top entry), matching the existing format: a short thematic title, then a `<ul>` of `<strong>Label:</strong> description` bullets covering user-facing highlights only (skip internal chores, CI tweaks, dependency bumps, etc. unless user-visible).
4. Commit separately with this message:

  ```
  docs: add v$1 changelog entry
  ```

- Do NOT push yet; Step 7 pushes everything once. Never create or push a git tag.

## Step 3: What's New entry

Add a matching entry for `$1` to `src/lib/whats-new.ts` (the in-app "What's New" panel — see PRD-0018):

1. Reuse the same review of `git log <previous-tag>..HEAD` from Step 2 rather than re-deriving it.
2. Add a new object as the **first** entry in the `WHATS_NEW` array (newest first) with `version: "$1"`, today's date, and 3-5 `highlights`. This is a short, hand-curated highlight reel, not a full changelog — pick the handful of changes a user would actually notice, phrased for them (not commit-message paraphrases). Skip pure bugfixes/chores unless user-visible.
3. Where a highlight matches an existing feature tour, wire up its `tourId` and `routePath` (see `src/lib/tours.ts` for available tour IDs and `src/main.ts` for route paths) so the panel can offer to walk the user through it. Leave both fields off when no tour fits.
4. Commit separately with this message:

  ```
  feat(whats-new): add v$1 highlights
  ```

- Do NOT push yet; Step 7 pushes everything once. Never create or push a git tag.

## Step 4: Demo assets

Regenerate the landing page screenshots and hero video/gif so they reflect the app as it looks in `$1`, since the UI has likely changed since these were last captured:

1. Run the `/generate-demo-assets` command (`both`) — it covers prerequisites (ffmpeg, gifsicle, Playwright's Chromium, a running `npm run dev`), regenerates `website/public/assets/screenshots/*.webp`, `demo.mp4`, `demo.gif`, and `demo.vtt`, and commits the result itself.
2. Skip this step only if the user explicitly says not to regenerate assets for this bump.

## Step 5: Comparison table check

Keep the tool comparison on the website (`website/src/pages/compare.astro`) honest — competitors ship on their own schedules, and we may have just shipped something that changes our own column:

1. Reuse the changelog from Step 2 to spot which of our rows are affected (features newly shipped in `$1` that a competitor column currently beats us on, or vice versa).
2. Check the other tools' current releases (the page's footnotes name each tool and the version/date it was last verified against) for features added or dropped since. Prefer primary sources (release notes, repo, docs) over marketing pages, and follow the existing footnote convention for anything not verified hands-on.
3. Update any changed cells and footnotes, and bump the `Last updated <Month Year> · reflects openEHR Explorer v<version>.` line at the bottom of the page to today's month and `$1`. Update that line even if no cells changed, since it records that the review happened.
4. Commit separately with this message:

  ```
  docs(website): refresh comparison table for v$1
  ```

- Do NOT push yet; Step 7 pushes everything once. Never create or push a git tag.

## Step 6: Windows download hosting

List the new version so the website serves its signed MSI and setup.exe from `openehr-explorer.dev` under `/downloads/$1/` (the Microsoft Store rejects redirecting URLs; see `RELEASING.md`, "Windows installer hosting"):

1. Append `$1` (without the `v`) on its own line at the end of `website/store-versions.txt`. Keep every older version listed, so earlier Store submissions stay valid.
2. Commit separately with this message:

  ```
  chore(website): list v$1 in store-versions.txt
  ```

- The release does not exist yet at this point, so the Pages workflow skips the version with a warning until it does. After the tag's release is published, tell the user to re-run the Pages workflow (`gh workflow run pages.yml`) so the downloads go live, and to check that the MSI is served from `openehr-explorer.dev` under `/downloads/$1/`.
- Do NOT push yet; Step 7 pushes everything once. Never create or push a git tag.

## Step 7: Push and open a PR

1. Push the current branch (`git push -u origin <branch>`) and open a **draft** PR titled `chore: bump version to $1` (Conventional Commits), if no PR is open for the branch yet.
2. Do NOT create, push, or delete any git tag (no `git tag`, no `git push --tags`, no `git push origin v$1`). Tagging triggers the release workflows and is done manually by the maintainer after the PR is merged.
3. Remind the user of the post-release follow-ups from Step 6 (tag, re-run the Pages workflow).
