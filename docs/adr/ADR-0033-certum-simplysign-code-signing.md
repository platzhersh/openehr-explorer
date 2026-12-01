# ADR-0033: Authenticode Code Signing via Certum SimplySign

**Date:** 2026-11-30
**Status:** Proposed (OEH-129)
**Supersedes:** [ADR-0029](ADR-0029-signpath-code-signing.md) (rejected)

---

## Context

Unsigned Windows installers get a new SHA-256 with no reputation on every release, and heuristic AV engines flag them (4/66 on VirusTotal for v0.10.3, see [ADR-0019](ADR-0019-virustotal-scan-submission.md)). SignPath Foundation declined the project's application on 2026-11-30 (not enough public recognition yet), so ADR-0029 never went live and was removed.

The maintainer ordered the Certum Open Source Code Signing certificate (SimplySign cloud variant, 365 days, subject "Open Source Developer, Christian Glatthard"). The private key lives in Certum's cloud HSM and is only usable through an authenticated SimplySign session. Logging in requires a one-time code (TOTP), and a hardware card cannot be used on GitHub-hosted runners, which is why the cloud variant was chosen.

## Decision

Sign Windows binaries in the `build-windows` CI job:

- **Login:** the third-party composite action [`jay0lee/certum-cloud-code-sign`](https://github.com/jay0lee/certum-cloud-code-sign) (Apache-2.0), pinned to a commit SHA. It installs SimplySign Desktop, generates a TOTP code from the `CERTUM_TOTP_SECRET` secret, logs in through the desktop app and exposes the certificate thumbprint and `signtool`.
- **Signing:** Tauri's `bundle.windows.signCommand` (passed with `--config` only when signing is enabled) runs `signtool sign /sha1 <thumbprint> /fd SHA256 /tr http://time.certum.pl /td SHA256` on the NSIS installer and the MSI (and the app exe inside them). Tauri restores the standalone `target/release` exe unsigned afterwards, so a separate `signtool sign` step signs it before the portable zip is packaged. The updater `.sig` is computed after signing, so it covers the signed installer (the old SignPath flow needed a separate re-sign step for this).
- **Gating:** signing runs only on tag pushes and manual runs, and only when `CERTUM_USERNAME` and `CERTUM_TOTP_SECRET` are set. Without them the job builds unsigned as before. Label-triggered PR builds never receive the secrets in a signing step.
- **Verification:** a final step runs `signtool verify /pa` on the app exe, installer and MSI, so a release build fails instead of shipping an unsigned binary by accident.
- **Timestamp:** Certum's RFC 3161 server, so signatures stay valid after the certificate expires.

## Alternatives considered

- **SignPath Foundation:** declined (see Context). Can be reapplied for once the project has more public signals; this ADR does not rule that out.
- **Azure Artifact Signing:** not available to individual developers in Switzerland.
- **Commercial individual certificate (e.g. SSL.com eSigner):** CI-friendly but costs a few hundred per year.
- **Signing manually on the maintainer's machine:** needs the SimplySign session locally for every release and breaks the tag-driven pipeline. Remains the fallback if the CI login proves too brittle.
- **Own login script instead of the third-party action:** less third-party trust, but re-implements GUI automation of SimplySign Desktop for little gain.
- **`ssign` or other direct-API signers:** newer and less established. Worth revisiting if the Desktop-based login causes trouble.

## Consequences

- **Secret sensitivity:** the TOTP secret is as sensitive as the signing key itself. It is passed to a third-party action, which is why the action is pinned by SHA and bumped only after reviewing the diff. The action downloads SimplySign Desktop from `files.certum.eu` without a hash or signature check, so trust rests on HTTPS to Certum and the action's pinned default version. Consider a dedicated GitHub environment with required reviewers if this becomes a concern.
- **Brittleness:** the login drives a GUI with keystrokes and infers success from the window closing, so a SimplySign Desktop update can break it. The failure mode is a failed release build (the verify step), not a silently unsigned release. Repeated failed logins can lock the Certum account; runs share one TOTP, so avoid overlapping signing runs.
- **Renewal:** the certificate expires after 365 days and the new one has a new thumbprint (the thumbprint is read from the logged-in session, so no config change is needed).
- **SmartScreen:** signing removes the unknown publisher but reputation still builds with downloads over time. AV false positives should drop but are not eliminated.
- **Not yet exercised:** the certificate is still under verification at Certum, so this pipeline has not run. The first tagged release (or a manual run with `build-windows: true`) after activation is the test; confirm there that the updater `.sig` verifies against the signed installer.
