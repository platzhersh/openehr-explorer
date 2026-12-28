# ADR-0030: Handling Vendor-Specific API Differences per `server_type`

**Date:** 2026-11-07
**Status:** Accepted
**Deciders:** Development Team
**Related:** ADR-0002 (medblocks-ui for form rendering), ADR-0010 (AQL-based listing), ADR-0027 (EHR-level AQL limitations), ADR-0011 (request instrumentation)

## Context

The app targets several CDRs through the openEHR REST API. Where the spec is precise and implemented consistently, one code path serves all of them. In practice each vendor deviates in small ways, and the deviations only show up against a real server, usually as an opaque 4xx.

Adding Better Platform (`cloud.better.care`) for composition creation exposed four independent deviations, each found by trial and error:

1. **Template example.** Better does not implement the standard Definition API `GET /definition/template/adl1.4/{id}/example` (it returns 404). It offers its own `GET <base_url>/rest/v1/template/{id}/example?format=FLAT&exampleFilter=INPUT`, outside the openEHR API root.
2. **FLAT media type.** EHRBase accepts only the older `application/openehr.wt.flat.schema+json`; Better rejects it with a 415 and lists `application/openehr.wt.flat+json` (the spec-current type, also used by FerroEHR) as accepted.
3. **Template id header.** The spec spells the header `openehr-template-id`. Better only recognises `openEHR-TEMPLATE_ID` (with an underscore) and ignores the `templateId` query parameter, answering 400 "Template id is missing".
4. **Web Template shape.** Better returns snake_case keys (`rm_type`, `in_context`, `node_id`, `min_op`) where EHRBase returns camelCase, and omits `name` on structural nodes such as `context` and `category`. medblocks-ui (ADR-0002) reads camelCase, so event groups rendered no fields, and nameless nodes rendered as the literal text "undefined".

These are the same kind of problem ADR-0027 describes for AQL. Without an agreed pattern, each fix risks becoming an ad-hoc `if server_type == ...` scattered through commands and views.

## Decision

Vendor differences are handled by **small, named, `server_type`-keyed functions at the boundary where the difference occurs**, never by forking views or stores per vendor.

1. **One function per deviation, keyed on `ServerType`.** Examples: `flat_composition_content_type` and `template_id_header` in `src-tauri/src/commands/composition.rs`. A `match` on `ServerType` (not a wildcard `if`) so adding a variant forces a decision. The default arm keeps the spec-correct behaviour.
2. **Spec-first, vendor fallback second.** Always try the standard openEHR endpoint first. If the vendor has its own endpoint for the same operation, call it only after the standard one fails (e.g. a 404 on the Definition API `/example`), and only for that `server_type`. Vendor endpoints are built from `base_url` (see CLAUDE.md), not from `api_root()`.
3. **Normalise vendor payloads at the boundary.** Shape differences in responses are fixed once, where the data enters the part of the app that expects one shape: `normalizeWebTemplate` in `src/lib/webtemplate.ts` converts snake_case keys to camelCase and fills missing node names before the template reaches medblocks-ui. Views and components see a single shape.
4. **Fail clearly on input the server can never accept.** Where the cause is user input rather than vendor behaviour (e.g. a bearer token containing a devtools ellipsis), validate when the value is saved and say what is wrong, instead of forwarding it to a server that answers with a generic 500.
5. **Verify against the real server, and record how.** A vendor workaround is only added after reproducing the failure against the actual CDR. The comment on the function states what was observed (error text, accepted media types) so the next reader can tell a still-needed workaround from a stale one.

Adding a new vendor quirk therefore means: write the keyed function (or the normalisation step), cover it with a unit test of the pure part, and add a row to the table below.

### Known vendor deviations

| Area                                  | EHRBase / spec                                                                                                                                                                                   | Better Platform                                                                                                                                                                                                                                                                                                                                                                                                                | Handled in                                                                                                                     |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
| Deleted-composition state and restore | no restore operation                                                                                                                                                                             | own `GET <base_url>/rest/v1/composition/{uid}/meta` (`deleted`) and `PUT .../restore`. The viewer shows the state and Restore button only for Better. From the Better CDR 5.x spec and cookbook; **not yet verified against a live server** (an exception to rule 5)                                                                                                                                                           | `better_composition_url` in `commands/composition.rs`                                                                          |
| Template example                      | Definition API `/example`                                                                                                                                                                        | own `/rest/v1/template/{id}/example` (fallback after 404)                                                                                                                                                                                                                                                                                                                                                                      | `commands/template.rs`                                                                                                         |
| FLAT media type                       | `...wt.flat.schema+json` (EHRBase), `...wt.flat+json` (spec, FerroEHR)                                                                                                                           | `...wt.flat+json`                                                                                                                                                                                                                                                                                                                                                                                                              | `flat_composition_content_type`                                                                                                |
| Template id header                    | `openehr-template-id`                                                                                                                                                                            | `openEHR-TEMPLATE_ID`                                                                                                                                                                                                                                                                                                                                                                                                          | `template_id_header`                                                                                                           |
| Template tags                         | no template tags                                                                                                                                                                                 | own `GET <base_url>/rest/v1/template?tags=…` (filter) and `GET .../template/tags?templateId=` (read), Better only. From the Better CDR 5.x spec and cookbook; **not yet verified against a live server** (an exception to rule 5)                                                                                                                                                                                              | `tag_filter_url`, `template_tags_url` in `commands/template.rs`; `useTemplateTags`                                             |
| Web Template keys                     | camelCase, names present                                                                                                                                                                         | snake_case, `name` missing on `context`/`category`                                                                                                                                                                                                                                                                                                                                                                             | `normalizeWebTemplate`                                                                                                         |
| Template overwrite                    | spec defines only `POST` (duplicate → 409); no update operation. EHRBase: `PUT <base_url>/rest/admin/template/{id}` (Admin API, admin role, fails with 422 if a composition uses the template)   | no overwrite needed: templates are versioned, a changed upload becomes a new active version and an identical one answers 409 (per the Better CDR 5.x docs; verified on a Better instance: an identical re-upload gave 409, a changed one 201)                                                                                                                                                                                  | `overwrite_target` in `commands/template.rs`, `supportsTemplateOverwrite` in `src/lib/templateOverwrite.ts`                    |
| Template delete                       | spec has no delete. EHRBase: `DELETE <base_url>/rest/admin/template/{id}` (Admin API, 202; 422 if a composition uses it)                                                                         | `DELETE <base_url>/admin/rest/v1/templates/{id}` (admin role, 204, removes all versions; prefix on a deployed server still to verify). FerroEHR: `DELETE <base_url>/rest/extensions/v1/admin/template/{id}` (extensions API, not under `<api_root>`; checked against the FerroEHR sandbox, whose OpenAPI lists only this route and answers the old `<api_root>/admin/template/{id}` with "no resource is served at this path") | `delete_target` in `commands/template.rs`, `supportsTemplateDelete` in `src/lib/templateOverwrite.ts`                          |
| Stored query delete                   | spec has no delete. EHRBase: `DELETE <base_url>/rest/admin/query/{name}/{version}` (Admin API, admin role; per the EHRBase docs, **not verified against a live server**, an exception to rule 5) | none known (no route offered). FerroEHR: `DELETE <base_url>/rest/extensions/v1/admin/query/{name}/{version}` (extensions API, physically deletes one version; route confirmed to exist on the FerroEHR sandbox, which answers a non-existent version with a 404 naming the stored query; a real delete was not run; 405 means the Admin API is off)                                                                            | `delete_stored_query_target` in `commands/query.rs`, `supportsStoredQueryDelete` in `src/lib/storedQueryDelete.ts`             |
| Template retire / unretire            | not offered (no documented route)                                                                                                                                                                | `PUT <base_url>/admin/rest/v1/templates/{id}/retire` and `/unretire` (admin role, 204; 404; 409 if already in that state): keeps all versions, inactive. Gentler than delete                                                                                                                                                                                                                                                   | `retire_target` in `commands/template.rs`, `supportsTemplateRetire` in `src/lib/templateOverwrite.ts`                          |
| Validate without saving               | the spec defines no operation                                                                                                                                                                    | own `POST <base_url>/rest/v1/composition/validate?templateId=…&format=FLAT`: 204 when valid, 400 with `code`/`userMessage` when not. No fallback pattern applies, so the Validate button only appears for Better. Based on the Better CDR 5.x REST API specification and error documentation; **not yet verified against a live server** (an exception to rule 5)                                                              | `composition_validate_url` in `commands/composition.rs`, `supportsCompositionValidation` in `src/lib/compositionValidation.ts` |

### Base path of the standard resources (OEH-30)

The standard openEHR resources (EHR, COMPOSITION, DIRECTORY, template, AQL) are built from `profile.api_root()` for **every** `server_type`; none keys the openEHR root on the vendor. The default root is `/rest/openehr/v1`, and a server that mounts it elsewhere is configured per profile with `api_path_prefix`. Better's `/rest/v1` is its own proprietary API (version probe, composition meta/validate, template tags), reached from `server_root()` as above; it is not where the standard resources live. Composition create, template and AQL calls against `cloud.better.care` worked through `api_root()` with no base-path deviation recorded, so a Better-specific root would be a fix for a problem that was never observed. The guard test in `commands/server.rs` fails on a hardcoded `/rest/openehr/v1`, and `standard_api_root_is_the_same_for_every_server_type` pins the decision. Not re-verified against a live Better server for this note.

## Consequences

### Positive

- Each deviation is one small, testable, greppable function; the common path stays spec-correct.
- Views, stores and medblocks-ui stay vendor-agnostic.
- New CDRs follow a known recipe rather than inventing one.

### Negative

- The workarounds encode observed behaviour of hosted servers that can change without notice. A fix for one vendor can silently go stale.
- Several `match` arms are not covered by automated tests against a real CDR, since CI has no Better instance; they were verified manually.
- `normalizeWebTemplate` converts every plain snake_case key. A vendor adding a legitimately snake_case key that medblocks expects would be altered (opaque dictionaries such as `localized_names` are deliberately left alone).

### Neutral

- Complements ADR-0027, which applies the same "verify against the real CDR, handle per case" approach to AQL.

## Alternatives Considered

### Per-vendor adapter classes

A trait implemented per CDR, owning every request and response.

- **Pros:** all vendor behaviour in one place.
- **Cons:** most operations are identical across vendors, so each adapter would mostly delegate; heavy for four small deviations.
- **Verdict:** rejected for now; revisit if deviations multiply per vendor.

### Ad-hoc `if server_type == ...` at each call site

- **Cons:** scatters vendor knowledge, hides the default, easy to miss a call site (the template-id header initially covered create but not update).
- **Verdict:** rejected; the keyed-function rule exists to prevent this.

### Ask users to configure content types and headers per profile

- **Cons:** pushes CDR internals onto users who picked a `server_type` precisely so the app would know them.
- **Verdict:** rejected.

## References

- ADR-0002 medblocks-ui, ADR-0010 AQL listing, ADR-0027 AQL limitations
- `src-tauri/src/commands/composition.rs`: `flat_composition_content_type`, `template_id_header`
- `src-tauri/src/commands/template.rs`: `get_template_example` fallback (Better: `exampleFilter` for input/output, no detail level)
- `src/lib/webtemplate.ts`: `normalizeWebTemplate`
- `src-tauri/src/commands/server.rs`: `normalize_bearer_token`
