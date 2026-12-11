# ADR-0036: `openehr-explorer://` Deep Links

**Date:** 2026-12-09
**Status:** Accepted
**Deciders:** Development Team
**Related:** OEH-173 (growth loops), OEH-174 (Linear), ADR-0014 (input validation), ADR-0015 (credential storage)

## Context

Explorer is local-first with no accounts, so nothing in it can invite another user. Growth has to come from files and links that leave the app. A link in a README, ticket or forum post should open a query, a server or a collection in the app, the way "Run in Postman" does.

Anything in a link is attacker-controlled input, and an import changes local state (editor text, server profiles, saved queries).

## Decision

Register the `openehr-explorer://` scheme with `tauri-plugin-deep-link` (desktop schemes in `tauri.conf.json`; runtime registration on Linux and in debug builds on Windows). `tauri-plugin-single-instance` (with its `deep-link` feature) is registered first so a link opens in the running window instead of a second one.

Four actions: `open-query`, `add-server`, `add-sandbox` (OEH-181; picks a built-in sandbox preset by id, so no URL travels in the link), `open-collection`. Plus an optional `src` tag for attribution (OEH-178).

- **Parse, then confirm, then apply.** `src/lib/deepLink.ts` parses against a whitelist (action, server type, `http(s)` URLs without userinfo, path-prefix charset, length limits, `src` pattern). `DeepLinkDialog.vue` shows what the link would do. Only after the user confirms does `stores/deepLink.ts` change anything or contact a host: a collection is downloaded after confirmation (the dialog shows the address that is actually downloaded and its host; for a GitHub repo link that is the raw file on `raw.githubusercontent.com`), and redirects are not followed, so no host other than the one shown is contacted.
- **No credentials.** A link with a credential-like parameter (matched on the normalised name, so `password`, `token`, `access_token`, `api_key`, `client_secret`, `authorization`, `pwd`, `username`, `auth`, `key` and similar), or credentials in a URL, is refused. A collection `url`'s own query string is checked the same way. `add-server` always creates a profile with no auth.
- **Collections** are a JSON file (`openehr-explorer.json`: `{ name, queries: [{ name, query }] }`) fetched over https, capped at 1 MB and 200 queries. A GitHub repo URL resolves to that file at the repo root. The file-based collection format (OEH-120) is not required.
- **Fallback for people without the app.** A custom scheme cannot fall back by itself, so badges link to `https://openehr-explorer.dev/open.html?action=…`, a static page that forwards the parameters to the scheme behind an explicit "Open in app" button and offers the installer next to it.

## Consequences

- One link works for people with and without the app, and nothing is applied silently.
- The parser is pure and unit-tested; the link surface is small and documented in the docs ("Links & Badge").
- A malicious link can at worst show a confirmation dialog or an error. It can put text in the editor or add profiles/queries only after confirmation, and it never runs a query.
- Registration depends on the installer (macOS, Windows) or on the first run (Linux AppImage).
