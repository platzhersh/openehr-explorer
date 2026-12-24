<p align="center">
  <img src="website/public/assets/og-image.png" alt="openEHR Explorer — Browse, query, and inspect any openEHR CDR, no curl required." width="600">
</p>

<p align="center">
  <a href="https://github.com/platzhersh/openehr-explorer/releases/latest"><img src="https://img.shields.io/github/v/release/platzhersh/openehr-explorer?color=blue" alt="Latest release"></a>
  <a href="https://github.com/platzhersh/openehr-explorer/releases/latest"><img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue" alt="Platforms"></a>
  <a href="https://github.com/platzhersh/openehr-explorer/releases"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fplatzhersh%2Fopenehr-explorer%2Fdata%2Fdocs%2Fdownloads-badge.json" alt="Total downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/platzhersh/openehr-explorer" alt="License"></a>
  <a href="https://github.com/platzhersh/openehr-explorer/actions/workflows/ci.yml"><img src="https://github.com/platzhersh/openehr-explorer/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://openehr-explorer.dev/"><img src="https://img.shields.io/badge/docs-openehr--explorer.dev-blue" alt="Documentation"></a>
</p>

# openEHR Explorer

A cross-platform desktop application for browsing, querying, and inspecting openEHR CDR instances (EHRBase, Better Platform, etc.) — a Postman alternative built specifically for openEHR.

Built with [Tauri](https://tauri.app) (Rust) + Vue 3 + TypeScript.

Maintained by Christian Glatthard ([@platzhersh](https://github.com/platzhersh)).

## Features

- **Server Connection Manager** — Save and switch between multiple CDR instances with auto version detection
- **Overview Dashboard** — Landing view with live, refreshable EHR/composition/template counts and connected server info
- **EHR Browser** — Paginated list with server-side AQL search (subject, namespace, system, modifiable, hasCompositions)
- **Composition Viewer** — Template-aware "pretty" view with human-readable labels, raw JSON, and FLAT format
- **Validate Without Saving** — Check a new or edited composition on the server before committing it (Better Platform)
- **FLAT Path Panel** — One-click copy of FLAT paths for SDK development
- **Template Browser** — Inspect Web Template trees, view OPT XML, drag-and-drop upload
- **AQL Query Runner** — Execute AQL queries with 3-layer autocomplete, tabular results, saved queries, CSV export
- **Request Inspector** — View all HTTP traffic with request/response details, copy as curl, Python (oehrpy / requests) or JavaScript
- **Keyboard Shortcuts** — Navigate with Cmd+1-6 (hold Cmd to see the keys), toggle inspector with Cmd+Shift+I, execute queries with Cmd+Enter, press `?` for the full list, and use arrow keys in trees and lists

## Supported CDRs

<table>
  <tr>
    <td align="center" width="25%">
      <a href="https://ehrbase.org"><img src="website/public/assets/cdrs/ehrbase.png" alt="EHRbase" height="40"></a><br>
      <sub>EHRbase</sub>
    </td>
    <td align="center" width="25%">
      <a href="https://www.better.care/better-platform/"><img src="website/public/assets/cdrs/better.png" alt="Better Platform" height="40"></a><br>
      <sub>Better Platform</sub>
    </td>
    <td align="center" width="25%">
      <a href="https://github.com/rubentalstra/FerroEHR">
        <picture>
          <source media="(prefers-color-scheme: dark)" srcset="website/public/assets/cdrs/ferroehr-dark.svg">
          <img src="website/public/assets/cdrs/ferroehr-light.svg" alt="FerroEHR" height="40">
        </picture>
      </a><br>
      <sub>FerroEHR</sub>
    </td>
    <td align="center" width="25%">
      <a href="https://specifications.openehr.org/releases/ITS-REST/latest/"><img src="website/public/assets/cdrs/openehr.svg" alt="openEHR" height="28"></a><br>
      <sub>Any other openEHR REST server</sub>
    </td>
  </tr>
</table>

## Screenshots

<p align="center">
  <img src="website/public/assets/demo.gif" alt="Screen recording of openEHR Explorer: adding a server profile and testing the connection, browsing EHRs, inspecting a Web Template, and writing an AQL query with template-aware autocomplete" width="800">
</p>

<table>
  <tr>
    <td><img src="website/public/assets/screenshots/01-ehr-browser.webp" alt="EHR Browser with a list of EHRs and a selected EHR's compositions"></td>
    <td><img src="website/public/assets/screenshots/04-templates.webp" alt="Template Browser with an interactive OPT tree"></td>
  </tr>
  <tr>
    <td><img src="website/public/assets/screenshots/02-composition-pretty.webp" alt="Composition Viewer's template-aware Pretty tab"></td>
    <td><img src="website/public/assets/screenshots/06-aql-runner.webp" alt="AQL Runner with a query and tabular results"></td>
  </tr>
</table>

## Installation

Download the latest build for macOS, Windows, or Linux from [GitHub Releases](https://github.com/platzhersh/openehr-explorer/releases/latest).

**macOS** — also installable via Homebrew:

```bash
brew install --cask platzhersh/openehr-explorer/openehr-explorer
```

**Windows** — get it from the Microsoft Store:

<a href="https://apps.microsoft.com/detail/xp8k7hl5sq52cw">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://get.microsoft.com/images/en-us%20light.svg">
    <img src="https://get.microsoft.com/images/en-us%20dark.svg" alt="Get it from Microsoft" width="200">
  </picture>
</a>

Or install via Scoop:

```bash
scoop bucket add openehr-explorer https://github.com/platzhersh/scoop-openehr-explorer
scoop install openehr-explorer
```

**Linux** (x86_64 and ARM64) — `.deb` (Debian/Ubuntu) or portable `.AppImage` (any distro). Use `amd64`/`arm64` for the `.deb` and `amd64`/`aarch64` for the `.AppImage`:

```bash
# .deb
sudo apt install ./openEHR.Explorer_<version>_<amd64|arm64>.deb

# or .AppImage
chmod +x openEHR.Explorer_<version>_<amd64|aarch64>.AppImage && ./openEHR.Explorer_<version>_<amd64|aarch64>.AppImage
```

Arch / Omarchy users: see the [installation docs](https://openehr-explorer.dev/docs.html#installation).

> **Ubuntu 24.04+:** running an AppImage requires `libfuse2t64` (`sudo apt install libfuse2t64`). On Ubuntu, prefer the `.deb`/APT install. AppImages released before the libwayland fix (≤ v0.9.2) crash on Ubuntu 26.04 with `EGL_BAD_PARAMETER`; workaround: `./*.AppImage --appimage-extract && rm -f squashfs-root/usr/lib/libwayland-* && ./squashfs-root/AppRun`.

See the [installation docs](https://openehr-explorer.dev/docs.html#installation) for troubleshooting (Gatekeeper/SmartScreen warnings).

### Windows security warnings

Windows SmartScreen or your antivirus may warn about, or block, the installer. A few engines on [VirusTotal](https://www.virustotal.com) occasionally flag it with generic or machine-learning verdicts such as `Generic ML PUA`, `Malicious` or `Trojan-Downloader.…Galirus`. These are **false positives** that Tauri/NSIS installers commonly trigger: the installer is a self-extracting package with a new SHA-256 and no reputation for each release, so heuristic engines may flag it. Sandbox runs of the installer show only normal installer behaviour (extracting files, creating shortcuts and uninstall registry entries) and no malicious network activity.

To check that your download is the genuine release:

1. Compare the file's SHA-256 with the digest GitHub shows next to the asset on the [Releases](https://github.com/platzhersh/openehr-explorer/releases/latest) page:
   ```powershell
   Get-FileHash ".\openEHR.Explorer_<version>_x64-setup.exe" -Algorithm SHA256
   ```
2. Open the VirusTotal link in the release notes (added automatically for each tagged release) or search for the hash on virustotal.com. A handful of generic detections against a large number of clean engines is expected.
3. Windows installers are **Authenticode-signed** (see the [code signing policy](#code-signing-policy)); you can check the signature under the file's Properties → Digital Signatures. SmartScreen reputation still builds with downloads over time, so a warning is possible for new releases. The `.sig` files on the Releases page are updater signatures used by the in-app updater, not Windows code signatures.
4. If you prefer, [build from source](#build); the repository is open.

Only if the SHA-256 matches the release asset: when SmartScreen shows "Windows protected your PC", click **More info → Run anyway**. If the hash does not match, do not run the installer. Should your antivirus quarantine a file whose hash matches, please report it as a false positive to the vendor and [open an issue](https://github.com/platzhersh/openehr-explorer/issues) with the vendor name and verdict.

## Prerequisites

Only needed if you're building from source:

- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) (v18+)
- Platform-specific dependencies for Tauri: see [Tauri Prerequisites](https://tauri.app/start/prerequisites/)

## Development

```bash
npm install
npm run tauri dev
```

## Build

```bash
npm run tauri build
```

## Tool Comparison

> **The Postman for openEHR** — but template-aware.

There is no dedicated developer GUI for openEHR. Developers currently reach for generic tools (Postman, curl) or heavyweight alternatives (openEHRTool v2 with Docker, Better Studio for Better Platform only, ehr-ctrl). openEHR Explorer fills that gap.

See the full, always-up-to-date **[Tool Comparison](https://openehr-explorer.dev/compare.html)** on the docs site for a feature-by-feature breakdown against openEHRTool v2, Postman/curl, Better Studio, and ehr-ctrl.

## Documentation

- [User docs & guides](https://openehr-explorer.dev/docs.html)
- [Tool comparison](https://openehr-explorer.dev/compare.html)
- [Online AQL editor](https://openehr-explorer.dev/editor.html) — try the editor in the browser; also on npm as [`openehr-aql-editor`](packages/aql-editor/)
- [PRDs](docs/prd/) — product requirements for each feature
- [ADRs](docs/adr/) — architecture decisions and rationale
- [RELEASING.md](RELEASING.md) — release process
- [website/](website/) — source for the docs/compare/brand-kit pages above (Astro + Vue, see `website/README.md`)

## Community

- [Announcement on openEHR Discourse](https://discourse.openehr.org/t/openehr-explorer-a-cross-platform-desktop-cdr-browser-macos-windows-linux/17229) — introduction, background, and discussion
- [openEHR Discourse](https://discourse.openehr.org/) — general openEHR community forum

## Star History

<a href="https://www.star-history.com/?repos=platzhersh%2Fopenehr-explorer&type=date&releases=&legend=bottom-right">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=platzhersh/openehr-explorer&type=date&theme=dark&legend=bottom-right" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=platzhersh/openehr-explorer&type=date&legend=bottom-right" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=platzhersh/openehr-explorer&type=date&legend=bottom-right" />
 </picture>
</a>

## Code signing policy

> **Status:** Windows releases are Authenticode-signed as described below. Windows SmartScreen or antivirus software may still warn about new releases while download reputation builds (see [Windows security warnings](#windows-security-warnings)).

Windows releases are signed with a [Certum Open Source Code Signing](https://shop.certum.eu/open-source-code-signing.html) certificate issued to the maintainer (subject "Open Source Developer, Christian Glatthard"). Only the app executable, NSIS installer and MSI built from this repository by the GitHub Actions workflow in [`.github/workflows/ci.yml`](.github/workflows/ci.yml) on GitHub-hosted runners for release tags (and manually triggered Windows builds) are signed. When signing is configured, the build fails if a binary comes out unsigned. See [ADR-0033](docs/adr/ADR-0033-certum-simplysign-code-signing.md).

- **Privacy:** the app talks to the openEHR servers you configure and to GitHub Releases for update checks. Release builds that include an Aptabase app key also send anonymous analytics to [Aptabase](https://aptabase.com/): a single `session_started` event per launch is sent regardless of your consent choice (once you have answered the consent dialog). Its only property is that choice, but Aptabase's built-in session metadata, including app version and OS, accompanies it. All usage and error events are sent only if you opt in under Settings. See the [privacy policy](https://openehr-explorer.dev/privacy.html), [ADR-0018](docs/adr/ADR-0018-aptabase-opt-in-usage-analytics.md) and [PRD-0016](docs/prd/PRD-0016-non-intrusive-install-tracking.md).

## Security

Security fixes are provided for the latest release only. To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

Apache 2.0 — see [LICENSE](LICENSE) for details.
