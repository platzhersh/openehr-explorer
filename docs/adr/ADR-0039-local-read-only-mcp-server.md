# ADR-0039: Optional Local MCP Server (Read-Only)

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
4. **Browser and DNS-rebinding protection.** The transport validates `Host` (only `localhost`, `127.0.0.1`, `::1`) and rejects any request that carries an `Origin` header, because browsers always send one and MCP clients do not. A web page can therefore not call the server, even with a guessed token.
5. **Read-only in v1.** Tools: `list_servers`, `list_ehrs`, `get_ehr`, `list_compositions`, `get_composition` (canonical or FLAT), `list_templates`, `get_web_template`. There are no create, update or delete tools. `list_servers` returns the public profile fields only; credentials never leave the credential store.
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
- **Not yet done:** marking MCP-originated requests in the Inspector, a per-profile exposure flag, and a title-bar indicator while the server runs.
- Adds `rmcp`, `axum` and `tokio-util` to the Rust dependencies.
