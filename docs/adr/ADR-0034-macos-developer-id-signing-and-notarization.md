# ADR-0034: macOS Developer ID Signing and Notarization

**Date:** 2026-12-01
**Status:** Accepted (OEH-153)

---

## Context

Release DMGs were ad-hoc signed. macOS Gatekeeper reports an ad-hoc signed, non-notarized download as "damaged", so users had to clear the quarantine attribute with `xattr -cr` (also printed as a Homebrew cask caveat). That is a poor first run, and it blocks listing the app in the official Homebrew cask repository (OEH-151).

The maintainer joined the Apple Developer Program, which provides a Developer ID Application certificate and access to Apple's notary service. `build-macos` in `.github/workflows/ci.yml` already contained import, signing and notarization steps, driven by `APPLE_*` secrets, but two problems kept them from working:

- The certificate import step's `if: env.APPLE_CERTIFICATE != ''` could not see the step's own `env`, so the import was always skipped.
- The import used `security import -A`, which lets any application use the key, and left the keychain and the `.p12` on the runner.

## Decision

Sign with a Developer ID Application certificate on every build that has the secrets, and notarize only release builds:

- **Certificate:** a Developer ID Application certificate, exported with its private key as a base64 `.p12` in `APPLE_CERTIFICATE` (password in `APPLE_CERTIFICATE_PASSWORD`). `APPLE_SIGNING_IDENTITY` names the identity. Without the secrets the build falls back to ad-hoc signing (`-`), so forks and local builds still work.
- **Import step gating:** a job-level `APPLE_CERTIFICATE_PRESENT` flag (`secrets.APPLE_CERTIFICATE != ''`) drives the step's `if:`. The certificate value itself is only in the import step's `env`, so `npm ci` and third-party actions never see it.
- **Keychain hygiene:** the key is imported into a temporary keychain with `-T /usr/bin/codesign` (not `-A`), the `.p12` is deleted right after import, and a final `always()` step deletes the keychain after the build, so later steps (such as the release upload) cannot use the signing identity.
- **Notarization gating:** Tauri submits to Apple whenever `APPLE_ID`, `APPLE_PASSWORD` (an app-specific password) and `APPLE_TEAM_ID` are set. The build exports them only when `NOTARIZE` is true: a `v*` tag build, or a manual `workflow_dispatch` run with the `notarize-macos` input (default off). PR and push builds are signed but never contact the notary service.
- **What is notarized:** Tauri notarizes and staples the `.app`. The DMG is signed but not notarized or stapled on its own, so `spctl -t install` on the DMG reports "Unnotarized Developer ID". The check that matters is on the app inside it: `spctl -a -vv -t exec` and `xcrun stapler validate`.

## Alternatives considered

- **Notarize on every build:** simplest, but every PR and push would submit to Apple's notary service. A first submission from a new account can take hours, and `cancel-in-progress` would cancel the waiting CI job on the next push, so it would also waste CI minutes.
- **Never notarize in CI, notarize manually per release:** breaks the tag-driven pipeline and reintroduces a manual step for every release.
- **Also notarize and staple the DMG in CI:** would make the DMG itself pass `spctl -t install` and Gatekeeper accept it offline. Costs one more Apple submission per release and adds `notarytool submit`/`stapler staple` steps for little user-visible gain, since the app inside is already notarized. Can be added later if it becomes useful.
- **Keep `-A` for key access:** the Tauri documentation's example, but it lets any application use the imported key. `-T /usr/bin/codesign` together with `set-key-partition-list -S apple-tool:,apple:` is enough for the build.
- **App Store distribution (OEH-150):** a separate, sandboxed distribution path that uses the same membership. It does not replace Developer ID signing for GitHub and Homebrew installs.

## Consequences

- **First run:** a first notarization from a new Apple account was slow (the CI job waited roughly an hour for Apple). Later submissions are normally quick.
- **Cancelling CI does not cancel the submission:** `notarytool` has no cancel command. A cancelled or superseded run still completes at Apple, but nothing consumes its result.
- **Secret sensitivity:** `APPLE_CERTIFICATE` and its password are the signing key. They are scoped to the import step only, but anyone who can edit the workflow on a branch that receives secrets could use them. Same-repo PRs receive the secrets; fork PRs do not.
- **Renewal:** the Developer ID certificate expires after about a year. After renewing, replace `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD` and `APPLE_SIGNING_IDENTITY`. The Apple Developer Program membership itself must also stay active.
- **Intermediate certificate:** a Mac that imports the `.cer` may show the identity as untrusted until Apple's "Developer ID - G2" intermediate certificate is installed. This matters only when exporting the `.p12` locally, not in CI.
- **Docs and release text:** the "not yet notarized" notes (Homebrew cask caveat, website install notes, troubleshooting) were removed or reworded for older releases only. They should ship together with the first notarized release.
- **Not yet exercised end to end:** notarization was verified on a CI build from a pull request run (before notarization was limited to tags). The release upload, updater manifest and Homebrew cask path still need to be confirmed on the first real `v*` tag build.
