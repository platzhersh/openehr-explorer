# ADR-0042: Optional Local MCP Server (Read-Only)

**Date:** 2026-12-13
**Status:** Accepted
**Deciders:** Development Team
**Related:** OEH-189 (Linear), PRD-0019, ADR-0011 (request instrumentation), ADR-0015 (credential storage), ADR-0016 (CSP)

## Context

AI tools such as Claude Code and Cursor speak the Model Context Protocol (MCP). Users who work with a CDR in openEHR Explorer cannot give such a tool access to the same servers without copying data by hand. The app already holds the server profiles, the credentials and the code that talks to each vendor's REST API.

An MCP server inside the app would expose all of that to other programs on the machine, and to whatever model those programs use. That needs an explicit, narrow design.

## Decision

1. **In-process server, off by default.** The server runs inside the Tauri app (not as a second binary), so it reuses the profile store, the keychain and the existing command functions. It starts only when `mcp_enabled` is true in `settings.json` and can be started and stopped at runtime from Settings.
2. **Streamable HTTP on loopback only.** `rmcp` (the official Rust SDK) with the Streamable HTTP transport, served by `axum` on `127.0.0.1`. The bind address is hardcoded. The port is configurable (default `7399`, 1024 to 65535). Stdio was rejected because it would need a second process without access to the running app's keychain and profiles.
3. **Bearer token on every request.** A random token (`oehr_` plus 244 bits from the OS CSPRNG) is generated on first enable and stored through `CredentialManager`, never in `settings.json`. It is compared in constant time. The Settings page shows it with copy buttons and can regenerate it, which takes effect at once.
4. **Browser and DNS-rebinding protection.** The transport validates `Host` (only `localhost`, `127.0.0.1`, `::1`) and rejects any request that carries an `Origin` header, since browsers send one on most cross-origin requests and MCP clients do not. `Origin` is not relied on alone: a cross-origin `no-cors` `GET` may omit it, so the bearer token (point 3) is the separate control that keeps a web page from reading data, and `Host` validation covers DNS rebinding.
5. **Read-only in v1.** Tools: `list_servers`, `list_ehrs`, `get_ehr`, `list_compositions`, `get_composition` (canonical or FLAT), `list_templates`, `get_web_template`. There are no create, update or delete tools. `list_servers` returns the public profile fields only; credentials never leave the credential store.
5a. **AQL (phase 2), still read-only.** `execute_aql` runs a query only after a local lint passes: a single statement that starts with `SELECT`, has a `FROM`, balanced quotes and brackets, and none of `INSERT/UPDATE/DELETE/DROP/ALTER/CREATE/TRUNCATE`. A rejected query never reaches the CDR. Rows are capped (default 100, max 500) and `rows_cut` says when rows were dropped. A query with neither `LIMIT` nor the deprecated `TOP` gets a `LIMIT` appended (cap + 1, so a cut can be detected) before it is sent, so the CDR does not return an unbounded result; `limit_added` says so. A query that already has `TOP` is sent unchanged (AQL forbids combining `TOP` and `LIMIT`) and `limit_added` stays absent, so it does not mark every query that lacked a `LIMIT`. `validate_aql` returns the same lint and also warns about a missing `LIMIT` and about the EHR-level `WHERE`/`ORDER BY` patterns of ADR-0027. `get_aql_paths` reads the Web Template (EHRBase camelCase or Better snake_case keys) and returns the archetypes to bind with `CONTAINS` and the value elements to `SELECT`, with the attributes to append per data type. A `write_aql` prompt and an `aql://cheatsheet` resource (syntax, value attributes, ADR-0027 limits, a working method) are served for clients that support them. CDR error text gets a plain-language hint when it matches a known pattern.

5b. **Terminology and versions (phase 3), still read-only.** `terminology_lookup`, `terminology_validate`, `terminology_expand_valueset` (count clamped to 1-100) and `terminology_subsumes` wrap the existing terminology commands. They send their arguments to the terminology server of the profile or, when the profile has none, to the global terminology server from Settings (a fresh installation defaults that to tx.fhir.ch), not to the CDR, so that is a second place data can go. The arguments are codes, systems and value-set identifiers, plus the free-text `filter` of `terminology_expand_valueset`; no patient data is involved unless a code identifies it or the `filter` text contains some, which a client can put there. `get_composition_versions`, `get_ehr_status_versions`, `get_composition_version_contribution` and `get_contribution` expose version history. Templates and compositions are also served as MCP resources through the templates `openehr://{server}/templates/{template_id}` and `openehr://{server}/ehrs/{ehr_id}/compositions/{composition_uid}` (path segments percent-encoded; parsing lives in `mcp/resources.rs`). Tool output is truncated with a marker at 60,000 characters. A resource larger than that returns an error instead, because its content is declared as JSON and a cut-off document would not parse.
6. **Reuse the command functions.** Tools call the same `commands::*` functions as the UI, so requests go through `send_instrumented` and appear in the Request Inspector.
7. **Bounded output.** Tool results are cut at 60,000 characters with an explicit `[TRUNCATED …]` marker; list tools take a page size capped at 100.

## Alternatives Considered

- **Stdio server in a separate binary.** No network surface, but it cannot reach the app's keychain and profile state without a second authentication step, and it needs shipping and updating a second artifact.
- **Unauthenticated localhost.** Any local process and any web page could read patient data. Rejected.
- **Write tools in v1.** A prompt-injected model could change or delete clinical data. Deferred; if added, behind a separate toggle and an in-app confirmation.
- **Per-profile "expose via MCP" flag.** Would let a production CDR stay out of reach. Not in v1, because every configured profile is readable once the server is on. Tracked in OEH-189.

## Consequences

- **Patient data reaches the model provider** of any connected client. Settings says so next to the toggle. The user decides which clients get the token.
- **New attack surface:** a listening socket and a long-lived secret. Mitigated by loopback binding, the token, `Host`/`Origin` checks, and being off by default. Another local process running as the same user can still read the token from the keychain; this is the same trust boundary as the profiles themselves.
- **Prompt injection:** composition free text is returned to the model unfiltered. One reason v1 is read-only.
- **Error handling:** if the port is in use, the server stays off and Settings shows the reason; saving settings does not fail.
- **The lint is a guard, not a parser.** It is conservative text analysis; it can pass a query the CDR then rejects, and it does not check paths against a template. The CDR stays the authority.
- **Not yet done:** marking MCP-originated requests in the Inspector, a per-profile exposure flag, and a title-bar indicator while the server runs.
- Adds `rmcp`, `axum` and `tokio-util` to the Rust dependencies.
