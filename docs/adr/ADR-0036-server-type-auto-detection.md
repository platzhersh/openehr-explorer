# ADR-0036: Server Type Auto-Detection

**Date:** 2026-12-11
**Status:** Accepted
**Deciders:** Development Team
**Related:** ADR-0030 (Vendor-specific API handling)

## Context

Users had to pick `server_type` (EHRBase, Better Platform, FerroEHR, Generic) by hand when creating a profile. A wrong choice silently produces wrong URLs and payloads. The openEHR REST spec defines no "which vendor are you" endpoint, so identification has to rely on vendor-specific signals.

## Decision

Add a Tauri command `detect_server_type(profile) -> { server_type, confidence, evidence, version }` and an **Auto-detect** button next to Server Type in the profile form. Detection probes in order and stops at the first match. Redirects are never followed; they are a signal.

| # | Probe | Credentials | Result |
|---|---|---|---|
| 1 | `GET {server_root}/rest/status` | none | XML with `<ehrbase_version>` → EHRBase (high); JSON with `server_version` + `openehr_rest_api_version` → FerroEHR (high) |
| 2 | `OPTIONS {server_root}/rest/v1` | profile auth | JSON with `solutionVersion` → Better Platform (high) |
| 3 | `GET {api_root}/definition/template/adl1.4` | none | 3xx redirect to `/sign-in` → FerroEHR (medium); 200/401/403 → Generic (low) |

Anything else is an error ("No openEHR API found…"), and the form keeps the user's current selection. The classifiers are pure functions with unit tests on captured response shapes; the fingerprints live together in `server.rs`.

A new profile starts with no server type selected, so the user must choose one or auto-detect it before saving. Detection fills the field only. `server_type` stays an explicit stored value and is never changed later without the user.

## Consequences

- Reverse proxies that hide `/rest/status` degrade to medium/low confidence, never to a wrong high-confidence answer.
- FerroEHR's public sandbox gates `/rest/status` behind its sign-in redirect, hence the medium-confidence redirect probe.
- The Better Platform fingerprint reuses the existing version-endpoint knowledge and is not verified against a live instance; revisit when one is available.
- Analytics: `server_type_detected` carries only the detected enum and the confidence.
