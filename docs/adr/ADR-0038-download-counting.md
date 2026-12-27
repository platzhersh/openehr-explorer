# ADR-0038: Count Installer Downloads Only

**Date:** 2026-12-12
**Status:** Accepted
**Deciders:** Development Team
**Related:** OEH-185 (Linear), OEH-25 (downloads-over-time chart), PR #452, ADR-0017 (Tauri updater with GitHub Releases), ADR-0024 (Astro/Vue marketing site)

## Context

The landing page shows a downloads badge and a downloads-over-time sparkline. Both summed `download_count` over **every** release asset. Two sources made that number much larger than the number of people who downloaded the app:

- **CI.** The Pages workflow runs `gh release download` for the MSI and `setup.exe` of every version in `website/store-versions.txt` (so the Microsoft Store and SmartScreen get a non-redirecting URL). It ran on every website push **and every PR**. GitHub counts each of those downloads. The v0.12.1 and v0.13.0 MSI/`setup.exe` counts (about 155 to 175 each, against single digits for comparable assets) were almost entirely CI.
- **Updater traffic.** The in-app updater fetches `latest.json` on every update check (ADR-0017). `latest.json` and the updater side files (`.sig`, `.zsync`, `.app.tar.gz`) are not user downloads, but they were counted.

On the day of the change the all-assets total was 2953 and the installers-only total was 1131. About 700 of those 1131 are still CI downloads from before the fix.

## Decision

1. **Only installer assets count as downloads:** `.dmg`, `.msi`, `-setup.exe`, `.deb`, `.AppImage` and the portable `.zip`. The filter is one regex, used by `downloads-snapshot.yml` and `scripts/growth-snapshot.sh`; keep the two in sync.
2. **Stop CI from inflating the count.** The Pages workflow skips the installer download on pull requests (nothing is deployed there) and caches the installers with `actions/cache`, so each version is normally fetched once. Do not add CI steps that download release assets on every run.
3. **Record both numbers.** Each daily snapshot in `docs/downloads-history.json` (on the `data` branch) now has `total` (all assets, unchanged for continuity) and `installers`.
4. **A shields.io endpoint badge.** shields' own `/github/downloads` badge cannot filter by asset. The snapshot workflow also writes `docs/downloads-badge.json` to the `data` branch, and the website and README use `img.shields.io/endpoint` pointing at it. The look is unchanged.
5. **Keep the history, rescaled.** Per-asset history was never stored, so the old curve cannot be recomputed. The sparkline plots `installers`; snapshots from before the first `installers` entry are multiplied by that entry's installers/total ratio so the curve joins up. A small footnote ("Installers only; data before <date> rescaled") flags the estimate. The ratio and cutover date come from the data, not from code.

## Alternatives Considered

- **Drop the old history and start the curve over.** Every point would be real, but the sparkline would disappear for days and lose three months of context. Rejected in favour of the footnoted rescale.
- **Subtract a fixed offset from old totals.** Early totals are smaller than any sensible offset, so the curve would go negative. Rejected.
- **Count everything and accept the noise.** The CI and update-check traffic made the headline number misleading and made every website change move it. Rejected.
- **Redirect Pages downloads through a counting endpoint.** This brings back the redirect that SmartScreen and the Microsoft Store reject. Rejected.

## Consequences

- The badge and sparkline now track installer downloads. Updater and CI traffic no longer move them.
- The rescaled part of the curve is an estimate and still shows the old spikes (7 to 8 Nov, 10 to 12 Dec), only at a smaller scale.
- GitHub counters cannot be reset, so the roughly 700 CI downloads already in the installer counts stay.
- **Known gaps:**
  - Downloads served from the `/downloads/` path on `openehr-explorer.dev` (GitHub Pages) are not counted anywhere. The website's Windows buttons prefer that URL, so the badge will under-count Windows from now on. Counting them needs a separate mechanism, for example a privacy-friendly event on the download buttons.
  - The installer cache is removed after 7 days without use, so a run after a long quiet period downloads each listed version once more. This is at most one extra download per version and file.
- The badge keeps showing the old shields value until the snapshot workflow has run once and written `downloads-badge.json` (trigger it with `workflow_dispatch` after merging).
