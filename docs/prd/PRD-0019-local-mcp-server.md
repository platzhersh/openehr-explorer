# PRD-0019: Local MCP Server

Version: 1.0
Date: 2026-12-13
Status: In progress (phases 1, 2 and 3)
Owner: openEHR Explorer
Linear: OEH-189
Related: ADR-0039

## Summary

An optional, read-only MCP server inside the desktop app, listening on localhost only, so AI tools on the same machine can look at the user's configured CDRs.

## Problem

Users who build or debug against a CDR want an AI assistant to help with templates, compositions and queries. Today they copy JSON from the app into the assistant by hand. The app already knows the servers, credentials and vendor differences.

## Goals

- Turn it on and off in Settings. Off by default.
- Read-only access to EHRs, compositions and templates of the configured servers.
- Copy-paste setup for Claude Code and clients that take a URL plus headers.
- No credentials ever returned; access limited to this machine and to clients holding the token.

## Non-goals

- Writing to a CDR (create, update, delete).
- Remote access, or any bind address other than `127.0.0.1`.
- Running without the desktop app.

## Phases

1. **(this PRD's first delivery)** Server, token, Settings UI. Tools: `list_servers`, `list_ehrs`, `get_ehr`, `list_compositions`, `get_composition`, `list_templates`, `get_web_template`.
2. **(delivered)** AQL: `execute_aql` (read-only, row-capped), `get_aql_paths` (paths and archetype ids from a Web Template), `validate_aql` (local lint), a `write_aql` prompt and an `aql://cheatsheet` resource.
3. Terminology lookups, versions and contributions, MCP resources.
4. Write tools, only if wanted: separate toggle, off by default, in-app confirmation for destructive calls.

## Requirements (phase 1)

- Settings: toggle, port, token (show, copy, regenerate), config snippets, live status and port-in-use errors.
- A warning next to the toggle that tool results, including patient data, go to the connected client's model provider.
- Tool results are size-bounded and say when they were cut.
- Requests without the token, with a non-local `Host`, or with an `Origin` header are rejected.

## Open questions

- Per-profile "expose via MCP" flag.
- Mark MCP-originated requests in the Request Inspector.
- Title-bar indicator while the server is running.
- Verified setup instructions for Claude Desktop (it needs a stdio bridge for HTTP servers; untested here).
