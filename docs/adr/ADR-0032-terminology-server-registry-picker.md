# ADR-0032: Terminology server picker backed by the HL7 registry

## Status

Accepted (OEH-152)

## Context

The terminology server URL was a plain text field with `https://tx.fhir.ch/r4` as default. Users had no way to discover other servers. HL7 publishes a machine-readable registry (`tx-servers.json` plus sub-registries per country/organisation).

## Decision

- The Rust backend (`commands/tx_registry.rs`) fetches the master registry and all sub-registries (avoids webview CORS), keeps R4 endpoints, de-duplicates by URL and caches the raw result in `~/.config/openehr-explorer/tx-registry-cache.json` for 24 h.
- Fallback chain: fresh cache, network, stale cache, snapshot bundled at build time (`src-tauri/resources/tx-servers-snapshot.json`, regenerated with `scripts/update-tx-snapshot.mjs`). The command never fails, so saving settings is never blocked.
- The UI is a combobox (`TerminologyServerSelect.vue`) whose value is the URL itself, so any custom URL stays valid. A `Test` action calls `{url}/metadata`.
- Registry fetches use a plain HTTP client, not the Request Inspector, because they are not openEHR requests.

## Consequences

- One extra outbound request to `raw.githubusercontent.com` (at most once per 24 h) when the picker is first used.
- The registry is advisory: public servers have no uptime guarantee (see the docs chapter "Terminology Servers").
