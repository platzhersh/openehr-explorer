# Releasing openEHR Explorer

This document describes how to cut a release. Releases are **tag-triggered**:
pushing a `v*` tag to `main` kicks off the entire build-and-publish pipeline.
There is no separate "click a button to release" step beyond that.

## TL;DR

```bash
# 1. Bump the version + changelog entry (two commits, see below)
/bump-version 0.5.0

# 2. Open a PR, get it merged to main

# 3. Tag the merge commit and push the tag
git checkout main && git pull
git tag v0.5.0
git push origin v0.5.0
```

Pushing the tag is the only manual trigger. Everything else — building for
all three platforms, creating the GitHub Release, generating the updater
manifest, and updating the Homebrew/Scoop/WinGet package listings — happens
automatically in CI.

## Step by step

### 1. Bump the version + write the changelog entry

Use the `/bump-version <version>` slash command
(`.claude/commands/bump-version.md`). It does this in two separate commits:

**Step 1 — version bump.** Updates the version string in all of the files
that need to stay in sync:

- `package.json`
- `package-lock.json`
- `src-tauri/Cargo.toml`
- `src-tauri/Cargo.lock`
- `src-tauri/tauri.conf.json`
- `website/src/pages/index.astro` (version badge)
- `website/src/pages/docs.astro` (Linux AppImage/deb install snippet)
- `src-tauri/linux/dev.openehr_explorer.Explorer.metainfo.xml` (AppStream screenshot URL, pinned to the release tag)

**Step 2 — changelog entry.** Adds a new `<h3>` entry under
`<section id="changelog">` in `website/src/pages/docs.astro`, following the existing
format (version + one-line theme, then a bullet list of user-facing
highlights), based on reviewing what actually changed since the previous
tag — not a raw commit-message dump. Commits that only touch the experimental `gpui-explorer/` directory (see its README) are never mentioned in the changelog, What's New or release notes; use `git log <prev-tag>..HEAD -- . ':!gpui-explorer'` to review.

**Comparison table check.** Reviews `website/src/pages/compare.astro` against
the current releases of the other tools it lists, and against what this
release changes in our own column. Updates any cells/footnotes that changed and
bumps the "Last updated … reflects openEHR Explorer v…" line at the bottom of
the page (even when no cells changed, so it records that the review happened).
Lands as its own commit, since it's a judgment call, not a mechanical edit.

The version bump and changelog stay separate commits on purpose: the version bump is mechanical and
verifiable (`git diff --stat` against a known file count), while the
changelog is a hand-written summary that needs judgment about what's
user-facing and worth mentioning.

### 2. Merge to `main`

Open a PR with the version bump + changelog commits, get it reviewed, and
merge it. The tag in the next step should point at this merge commit.

### 3. Tag and push

```bash
git checkout main && git pull
git tag v0.5.0          # must match the version.
git push origin v0.5.0
```

Pushing the tag is what triggers the release build in `.github/workflows/ci.yml`.
The frontend/rust check jobs also run again on the tag, but the interesting
jobs are the platform builds:

| Job | Runs on | What it does |
|---|---|---|
| `build-macos` | tag push (also every push/PR, but only uploads on a tag) | Universal DMG, code-signs if Apple secrets are configured, uploads DMG + updater artifacts to the GitHub Release |
| `build-windows` | tag push, manual `workflow_dispatch` with `build-windows: true`, or the `build-windows` label on a PR | NSIS installer, Authenticode-signs the app exe, NSIS installer and MSI with the Certum SimplySign certificate on tag pushes and manual runs when the `CERTUM_*` secrets are set (see ADR-0033), builds a portable zip (app exe + LICENSE), uploads the NSIS installer, the MSI and the portable zip to the Release, submits them to VirusTotal (tag pushes only) |
| `build-linux` | tag push, manual `workflow_dispatch` with `build-linux: true`, or the `build-linux` label on a PR | `.deb` + `.AppImage`, uploads to the Release |
| `publish-updater-manifest` | after all three builds, tag push only | Generates `latest.json` (used by the in-app Tauri updater) from the release assets and uploads it, then appends the VirusTotal report links (by SHA-256) for the Windows installers to the release notes |
| `publish-homebrew-cask` | after `build-macos`, tag push only | Pushes an updated Cask to `platzhersh/homebrew-openehr-explorer` (needs `HOMEBREW_TAP_TOKEN`; no-ops if unset) |
| `publish-scoop-bucket` | after `build-windows`, tag push only | Pushes an updated manifest to `platzhersh/scoop-openehr-explorer` (needs `SCOOP_BUCKET_TOKEN`; no-ops if unset) |

The GitHub Release itself is created automatically by `softprops/action-gh-release`
the first time a build job uploads to that tag — you don't create it by hand,
and it's published (not a draft) as soon as it exists.

### 4. WinGet (automatic, separate workflow)

Once the GitHub Release transitions to `released` (i.e. it's published — which
happens as soon as the jobs above create it), `.github/workflows/winget.yml`
fires on the `release: [released]` event and updates the `winget-pkgs`
manifest via `winget-releaser`. This requires `WINGET_TOKEN` (a classic PAT
with `public_repo` scope); it no-ops silently if unset.

> Caveat: `winget-releaser` can only update an *existing* WinGet manifest.
> The very first submission for a new package has to be authored and opened
> by hand — see issue OEH-5.

### 5. Verify

After the workflow run finishes:

- Check the [Releases page](https://github.com/platzhersh/openehr-explorer/releases)
  — all three installers (`.dmg`, `.exe`, `.deb`/`.AppImage`) plus `latest.json`
  should be attached.
- If you're testing the auto-updater, launch a build from the *previous*
  version and confirm it detects and installs the new one.
- Check the Homebrew tap and Scoop bucket repos picked up the version bump
  (if their tokens are configured).

## Manual/ad-hoc builds (not a release)

You can build Windows or Linux installers off any branch without cutting a
release by running the `CI` workflow manually (`workflow_dispatch`) from the
Actions tab, with `build-windows` and/or `build-linux` set to `true`. This
builds the installers as workflow artifacts only — it does **not** create or
attach anything to a GitHub Release, since that only happens on `refs/tags/*`.

On a pull request, add the `build-windows` and/or `build-linux` label to run that
build in the PR's pipeline (the same artifacts-only behavior applies). Labels
need to exist in the repo first; adding one re-runs the PR's CI. Only PRs from
branches in this repository are built; PRs from forks are skipped.

## Windows code signing

Windows binaries are Authenticode-signed in the `build-windows` job with the
Certum Open Source Code Signing certificate (SimplySign cloud, subject "Open
Source Developer, Christian Glatthard"). See ADR-0033 for the design.

- **What is signed:** the NSIS installer and the MSI (and the app exe inside
  them) by Tauri itself through `bundle.windows.signCommand`, plus the
  standalone app exe in a separate step (Tauri restores it unsigned after
  bundling), which the portable zip packages. The updater `.sig` is computed
  over the signed installer.
- **When:** tag pushes and manual `workflow_dispatch` runs, only when
  `CERTUM_USERNAME` and `CERTUM_TOTP_SECRET` are set. Label-triggered PR
  builds never sign.
- **How:** the pinned `jay0lee/certum-cloud-code-sign` action installs
  SimplySign Desktop and logs in with a TOTP code generated from the secret,
  which puts the certificate in the runner's cert store. A final step runs
  `signtool verify /pa` and fails the build if a binary is unsigned.
- **One-time setup:** in the Certum SimplySign account, enable the mobile app
  / token authentication and copy the Base32 TOTP secret (the `secret=`
  value of the `otpauth://` URI shown as a QR code when pairing). Store it as
  `CERTUM_TOTP_SECRET`, and the account login as `CERTUM_USERNAME`. Treat the
  TOTP secret like the private key: anyone holding it can sign as the
  project.
- **Renewal:** the certificate is valid for 365 days. Renew before it expires
  (order date 2026-11-29), otherwise the `Verify Authenticode signatures`
  step fails and releases stop.
- **Updating the action:** it receives the TOTP secret. Review the diff
  between the pinned SHA and the new one before bumping.
- **Debugging:** if the SimplySign login fails, start a manual run with the
  `certum-debug` input. Its screenshots show the login screen and username and
  are uploaded as an artifact anyone with repo access can download, so delete
  the artifact afterwards and never use it on tag releases. Each run makes up to
  two login attempts, and repeated failures can lock the Certum account, so do
  not rerun in a loop.

### False-positive reports

Each release has a new hash, so signing is the lasting fix, but a new or
unsigned build can still trip heuristic engines. Check the VirusTotal links in
the release notes. For a flagged file, submit a false-positive report to that
vendor with the SHA-256 and the VirusTotal report link, and record the vendor,
date and reply in the tracking issue (OEH-129), then re-scan after a few days.

## Required secrets

Most of the pipeline degrades gracefully (skips the optional step) if a
secret isn't configured, rather than failing the release:

| Secret | Used for | Behavior if missing |
|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Signing updater artifacts | Updater artifacts (`.sig`) aren't produced; auto-update won't work for that release |
| `CERTUM_USERNAME` / `CERTUM_TOTP_SECRET` | Authenticode-signing the Windows binaries with the Certum SimplySign cloud certificate — see [Windows code signing](#windows-code-signing) and ADR-0033 | The signing steps are skipped; Windows installers ship unsigned |
| `APPLE_CERTIFICATE` / `APPLE_CERTIFICATE_PASSWORD` / `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID` / `APPLE_SIGNING_IDENTITY` | macOS code signing + notarization | Falls back to ad-hoc signing (`-`); users see "unidentified developer" instead of notarized. Notarization only runs for `v*` tag builds, or a manual CI run with the `notarize-macos` input (PR/push builds are signed but not notarized) |
| `APTABASE_APP_KEY` | Opt-in usage analytics | Analytics plugin disables itself at runtime |
| `HOMEBREW_TAP_TOKEN` | Publishing the Homebrew Cask | `publish-homebrew-cask` skips with a notice |
| `SCOOP_BUCKET_TOKEN` | Publishing the Scoop manifest | `publish-scoop-bucket` skips with a notice |
| `WINGET_TOKEN` | Publishing the WinGet manifest | `winget.yml` job condition is false; nothing runs |
| `VT_API_KEY` | VirusTotal scan of Windows installers | Scan step is skipped (only runs on tag pushes anyway) |

None of these being unset blocks a release from happening — they only widen
or narrow which distribution channels get updated.
