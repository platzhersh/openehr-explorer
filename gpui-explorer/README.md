# openEHR Explorer — GPUI clone (just for fun)

> **⚠️ Experimental.** This is a proof-of-concept experiment (OEH-130), not a supported part of openEHR Explorer. It is not
> built, tested, packaged or released with the app, is not covered by the app's CI release pipeline, and is deliberately
> **not mentioned in the release notes or changelog**. Expect missing features and rough edges.

A ~700-line [GPUI](https://crates.io/crates/gpui) (Zed's GPU UI framework) port of four screens of
openEHR Explorer: **Dashboard, EHR Browser, Templates (Web Template tree), AQL Runner**.
It is a toy. By default data is in-process and mirrors `scripts/demo-assets/mock.js`. With `--server` it talks to a
real openEHR CDR (see below). Still missing (see "Ported later" and "Not ported" below):
tours, What's New and the in-app updater.

```bash
cd gpui-explorer
cargo build --release
# --demo forces the generated demo data; without it the app connects to your stored default server profile
./target/release/openehr-explorer-gpui --demo --view aql --run --rows 10000
#   --view dashboard|ehrs|templates|aql|servers|settings   --demo   --ehrs N   --rows N   --select   --run   --bench-scroll
```

`xattr 0.2.3` (transitive, via gpui's http client) fails against current `libc` (`ENOATTR` removed on
Linux), so `vendor/xattr` is a small patched copy: the "no such attribute" constant is `ENODATA` on Linux/Android and
`ENOATTR` on macOS and the BSDs.

## Network mode

```bash
export OEH_USER=ehrbase-user OEH_PASSWORD=ehrbase-password      # or OEH_TOKEN for bearer auth; never on argv
./target/release/openehr-explorer-gpui --server http://localhost:8080/ehrbase --view ehrs
#   --api-prefix /rest/openehr/v1   (default; "" means base URL is the openEHR root)
#   --server-type ehrbase|better_platform|ferro_ehr|generic   (default generic; picks the vendor admin routes)
#   --query "SELECT ... FROM EHR e CONTAINS COMPOSITION c LIMIT 50" --view aql --run
```

`src/net.rs` makes the same calls as the Rust backend: `/rest/status` (EHRBase) with a template-list fallback for
connection tests, EHR paging via AQL (`LIMIT n+1`/`OFFSET`, retrying without `ORDER BY` when the CDR rejects it, as
EHRBase does), `/definition/template/adl1.4` (+ Web Template with `application/openehr.wt+json`), and
`/query/aql`. A shared Tokio runtime does the I/O; results are applied on GPUI's thread. Rows are stored flat
(`Vec<SharedString>` + column count), so arbitrary AQL result shapes cost no extra per-row allocation.

Tested two ways. `bench/mock-cdr.mjs` is an EHRBase-like mock (Basic auth, rejects `ORDER BY` on EHR attributes) used for
auth, paging and analytics checks. It was also run, **read-only**, against the public sandbox
`https://sandbox.ehrbase.org/ehrbase` (EHRBase 2.33.0, reads need no credentials): EHR paging, 506 templates with
Web Template trees, compositions, and AQL all work (`gpui-sandbox-*.png`). That run caught two bugs the mock could not:
`/rest/status` answers XML unless `Accept: application/json` is sent, and the template list needs to be virtualized.
EHRBase 2.33 still rejects `ORDER BY` on EHR attributes, so the retry path is needed. Not tested against Better Platform.
The write paths (create/delete) were exercised only against `bench/mock-cdr.mjs`, never against a real CDR.

## Server profiles (Servers tab) — compatible with the Tauri app

The **Servers** tab reads and writes the *same* profiles the Tauri app uses, so you can switch between the two:

* `<config>/openehr-explorer/profiles.json` (`$XDG_CONFIG_HOME`, else `%APPDATA%` on Windows, else `~/.config`, resolved by the very same `paths.rs` the Tauri app compiles),
  same JSON shape, secrets stripped.
* Secrets go to the OS keychain (service `openehr-explorer`, account `<profile id>:<field>`), or the encrypted-file
  fallback (`credentials.enc` + `.key`). This uses the **very same `credentials.rs`** the Tauri app compiles
  (`#[path = "../../src-tauri/src/credentials.rs"]`), so the formats cannot drift.
* Behaviour mirrors the Tauri commands: empty password/token on save = keep the stored one, saving preserves the default
  flag, delete removes all four secret fields, "Set default" toggles, and the active profile on launch is the default one
  (else the first). Test Connection is the same authenticated `GET …/definition/template/adl1.4`.

Form: name, base URL, server type, auth (none/basic/bearer), API path prefix, terminology URL, with a small built-in text
field (typing, paste, arrows, Home/End, Tab, `Ctrl+U` clear, Enter = save, Esc = cancel; no IME or selection yet). Admin
credentials are preserved as stored but not editable here. Launching with no flags connects to the active stored profile;
use `--demo` for the built-in demo data, or `--server URL` to override.

Verified two ways: unit tests against a `profiles.json` fixture in the Tauri format, and a cross-check running the Tauri
app's own `load_stored_profiles`/`get_profile_by_id`/`save_server_profile` against files written by this app and vice versa.

## Every tab follows the active server profile

Dashboard, EHR Browser (including its composition screen), Templates and AQL Runner all read from the **active profile** (the default one, else
the first; change it with *Use* on the Servers tab, which reloads everything). Each tab header names the server it is
showing, or says "demo data" when no profile is active.

* **Dashboard ("Overview"):** the stat cards are links like in the Tauri app (EHRs and Compositions open EHR Browser, Templates opens Templates), the "Connected Server" card (name, URL, type, status, version) opens Servers, and with no active profile an onboarding card ("+ Add Your First Server" / "Go to Servers") points there. Counts are server-side exactly like the Tauri dashboard (`COUNT` on concrete leaf paths, since EHRBase rejects
  `COUNT` on whole objects; integer, float or string results all parse) plus the template count, with Refresh.
* **EHR Browser:** paged EHR list from the server (+ Refresh, Load more), compositions of the selected EHR, and search + sort as in
  the Tauri app:
  * **Search** is the same small query language (`src/search.rs`, ported from `EhrBrowser.vue` + `ehr.rs`): a bare token
    is an EHR-id prefix, with `subject:`, `namespace:`, `system:`, `modifiable:true|false`, `hasCompositions:true`,
    `hasDirectory:true|false` and `created-on|before|after:YYYY-MM-DD` keys. It runs 600 ms after you stop typing or
    on Enter, Esc/Clear returns to the list, validation errors and filter chips use the Tauri wording. A full UUID uses
    equality; a *partial* id prefix has no working AQL predicate, so the CDR is paged in 200-row chunks (cap 2000) and
    filtered client-side; `hasDirectory` checks `GET /ehr/{id}/directory` (8 at a time). Results are capped at 200
    ("Showing first 200 results"). As in Tauri, `hasCompositions:false` and the date filters are rejected with the same
    messages (EHRBase can't express them).
  * **Sort** by Created date / EHR ID / System ID with an Asc/Desc toggle (`ORDER BY` with an `e/ehr_id/value ASC`
    tiebreaker). If the CDR rejects `ORDER BY` (EHRBase does) the list is re-fetched unsorted, the controls dim and
    "Sorting isn't supported by this server — showing default order." appears.
  The **Filters** form and **History** are described under "Ported later" below.
* **Composition screen** (opened from EHR Browser, like the Tauri app; there is no Compositions tab): click a composition to fetch it in canonical **JSON** and **FLAT**
  (FLAT media type chosen by server type, as in the Tauri backend); the two requests are independent, so JSON shows
  as soon as it arrives and a server/template without FLAT support only affects its own tab.
* **Templates:** template list and Web Template trees of the active server.
* **AQL Runner:** a real code editor (`src/editor.rs`, pure and unit-tested) with AQL syntax highlighting (`src/aql_syntax.rs`):
  keywords, functions, RM types, archetype/node predicates, paths, strings, numbers, `$params` and `--` comments get their own
  colours; line-number gutter and current-line highlight. Editing: selection (Shift+arrows, mouse drag, double-click word,
  triple-click line, Ctrl+A), Ctrl+C/X/V, undo/redo with typing coalescing (Ctrl+Z / Ctrl+Y), word navigation and deletion
  (Ctrl+arrows/Backspace/Delete), smart Home, auto-indent on Enter, bracket and quote auto-closing (skip-over, pair delete,
  wrap selection), Tab/Shift+Tab indent, Ctrl+/ comment toggle, Ctrl+D duplicate line, keyword autocomplete popup
  (Up/Down, Tab/Enter, Esc) and a **Format** button (upper-case keywords/types, one clause per line). Runs with
  **Ctrl+Enter** or the Run button; in demo mode the query is not executed. Not implemented: IME, find/replace, multi-cursor.

![AQL editor](screenshots/gpui-aql-editor-selection.png)

Checked against the mock and the public sandbox (switching profiles from the Servers tab repoints all of the above:
the sandbox shows its own 1,422 EHRs / 11,504 compositions / 506 templates).

## Analytics (Aptabase)

The official `tauri-plugin-aptabase` is Tauri-only; this uses the community
[`aptabase-rs`](https://crates.io/crates/aptabase-rs) SDK (unofficial, needs a Tokio runtime). Same policy as the app:
**off by default**, active only when you opt in (the Settings toggle, which is shared with the Tauri app — so an opt-in made there also
enables it here — or the `--analytics` flag) **and** an App Key (`APTABASE_APP_KEY`, compile-time like the Tauri
app, with a runtime env fallback for testing; self-hosted `A-SH-` keys also need `--analytics-host`). Events are
coarse (`app_started`, `connection_result`, `view_opened`, `aql_run`, `app_exited`); never query text, EHR/composition
ids, server URLs or credentials. Verified against the mock: nothing is sent without opting in, without a key or with an
invalid key or host (these are rejected up front and reported in Settings). Opting out stops the flusher and discards any
queued events; it never blocks.

## Reproducing the screenshots / numbers (headless Linux)

GPUI needs a Vulkan device and a window manager (its X11 refresh loop only starts after Map/Visibility
events). Here: Xvfb + openbox + Mesa lavapipe (software Vulkan), see `bench/xenv.sh`.

```bash
./shot.sh screenshots/gpui-04-aql.png --view aql --run         # GPUI screenshot
bench/gpui-bench.sh                                            # GPUI numbers
(cd .. && npm ci && npx vite build)                            # finish the build first...
(cd .. && npx vite preview --port 4173 &)                      # ...then serve it
until curl -sf localhost:4173 >/dev/null; do sleep 1; done     # wait until it answers
node bench/vue-bench.mjs .. screenshots                        # real Vue app numbers + screenshots
```

The reference is the **real Vue frontend** (production `vite build`) in headless Chromium, with the repo's own
Tauri-IPC mock (`scripts/demo-assets/mock.js`) — *not* the native Tauri/WebKitGTK shell.

## Results (4 vCPU container, no GPU, everything software-rendered)

Re-run on 2026-12-05 with the later features included (GPUI release build, Vue production build, measured back to back on the same container).
Absolute numbers are not comparable with earlier runs on other containers (this one is slower for both stacks): compare the two columns of one run.

| | Vue (Chromium) | GPUI |
|---|---|---|
| Startup → first UI (median of 5) | 138 ms browser launch + 453 ms page load ≈ **591 ms** | **~104 ms** (spawn → first `render()`) |
| Idle memory (PSS) | **318 MB** (8 processes) | **~126 MB** (1 process) |
| Frontend artifact | 1.1 MB `dist/` (+ a ~290 MB browser runtime) | 40.5 MB self-contained binary (25 MB before `reqwest`/`tokio`/TLS were added) |

AQL Runner, click *Run* → rows on screen, then scroll the whole table in 300 frames:

| Rows | Vue: run→render | Vue: memory | Vue: DOM nodes | Vue: scroll fps (p95 frame) | GPUI: run→render | GPUI: memory | GPUI: scroll fps (p95 frame) | GPUI: `render()` CPU p95 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | 27.9 ms | 362 MB | – | – | 1.7 ms | 128 MB | 25.5 (48.1 ms) | 0.19 ms |
| 1,000 | 99.9 ms | 394 MB | 10,263 | 60 (16.7 ms) | 2.4 ms | 131 MB | 21.3 (48.2 ms) | 0.21 ms |
| 10,000 | 1.62 s | 687 MB | 100,263 | 18.7 (66.7 ms) | 12.4 ms | 134 MB | 21.2 (48.1 ms) | 0.19 ms |
| 50,000 | 8.07 s | 2.07 GB | 500,263 | **4.3 (316.7 ms)** | 51.4 ms | 144 MB | 21.1 (48.1 ms) | 0.17 ms |
| 1,000,000 | – | – | – | – | 828 ms | 403 MB | 21.2 (48.1 ms) | 0.19 ms |

Previous run (another, faster container, before the saved-query/export/versions/EHR-write/OPT features): Vue ≈ 512 ms startup, 338 MB idle, 949 ms / 4.8 s for 10k / 50k rows;
GPUI ≈ 67 ms startup, ≈ 109 MB idle, 5.8 ms / 27 ms for 10k / 50k rows, ~31 fps. The ratios are similar (startup 7.6× → 5.7×, 50k rows 178× → 157×), but this data cannot say how much of
GPUI's difference is the new features and how much the machine: that needs the pre-#397 commit built and measured here.

## Read this before believing the numbers

* **The AQL comparison is partly architecture, not framework.** The real app renders results as a plain
  `<table>` (no virtualization); the GPUI clone uses `uniform_list`, which only builds visible rows.
  Virtualizing the Vue table would close most of the gap at 10k–50k rows.
* **GPUI frame rate is capped by software rendering here.** GPUI stays at ~21 fps (48 ms frames) at every row
  count: that is lavapipe rasterizing a full 1440×960 frame + Xvfb present, not list cost. On a real GPU
  it would not be limited this way. Use the `render()` CPU column for the framework's own cost. Chromium
  scrolls with the compositor, so it hits 60 fps on small tables.
* GPUI startup is measured to the first `render()` call, which excludes the first present (≈ one frame);
  Chromium's is to two animation frames after the sidebar appears and includes browser process launch.
  The real Tauri app spawns WebKitGTK rather than Chromium (not measured; likely comparable memory).
* GPUI's "run→render" is the time to build the rows in-process; Vue's includes the mocked IPC, reactive
  update, layout and two animation frames. The real app would add JSON (de)serialization over IPC.
* Memory is PSS (shared pages split across processes), summed over the Chromium process tree.
* One run per scenario (startup: median of 5). Treat differences under ~20% as noise.

## Settings

The Settings view edits the same `settings.json` as the Tauri app (terminology server URL, update check, tours, analytics opt-in).
Fields this PoC does not use (updates, tours) are preserved and written back unchanged. Analytics stays opt-in and the toggle applies immediately; it is off by default.

## Request Inspector

A bottom drawer like the Tauri app's (ADR-0011): toggle with **Ctrl/Cmd+Shift+I** or by clicking the header (collapsed → half → full), or use the Collapse/Half/Full buttons.
Every HTTP request the client sends is logged through one choke point (`net::Profile::send_logged`), with a *pending* entry that is updated in place when the response (or failure) arrives, exactly like the Tauri backend:
method, URL, request/response headers (`Authorization`, `Cookie`, `Set-Cookie` redacted), response body (the log copy of the *response* body is capped at 2 MB, the caller still gets the full body; request bodies are not capped), status, duration, error.
The list holds the newest 500 requests and can be filtered by path text, method and status class (2xx/3xx/4xx/5xx/failed); *Clear* asks for confirmation.
The detail view has Request/Response tabs with a summary, headers, a Pretty/Raw body viewer (virtualized, so 2 MB bodies scroll smoothly), *Copy* for the body and *Copy cURL*.
The model and helpers (`src/inspector.rs`) are pure and unit-tested; the panel is `src/inspector_ui.rs`.
Response and request bodies are syntax-highlighted as **JSON, XML or HTML** (`src/highlight.rs`: language from the Content-Type, else sniffed; JSON keys/strings/numbers/literals, tags/attributes/values/comments/doctype/entities with comment and tag state carried across lines). *Pretty* pretty-prints JSON and re-indents minified XML/HTML; *Raw* shows the body as received. The composition screen's JSON and FLAT views use the same JSON highlighting.
Not ported: the Tauri FLAT body viewer's tree mode and the guided tour (long lines scroll sideways, see "Ported later").

![Request Inspector](screenshots/gpui-inspector-half.png)

## Ported later (gap analysis against the Tauri app)

Compared with the Tauri app's views and commands, these were missing and are now ported. Pure logic is unit-tested
(`saved_queries.rs`, `export.rs`, `net.rs`); the GPUI glue is `src/features.rs`.

* **AQL: saved queries.** *Save query* / *Saved (n)* use the **same `saved_queries.json`** as the Tauri app
  (`{ "queries": [{ id, name, query, server_id, created_at }] }`), listed per active server plus the ones saved for no server;
  *Load* puts the query into the editor, *Delete* removes it.
* **AQL: export.** *Export CSV*, *Export JSON* and *Copy* (tab-separated, for spreadsheets) follow `serializeResults` in `AqlRunner.vue`:
  CSV has a `#` row-number column and quotes every cell, TSV flattens tabs/newlines, JSON is an array of objects keyed by
  column. Uses the native save dialog; where the platform can't open one it writes `aql_results.<ext>` to the home directory and says so.
  Differences: headers are the column names shown in the grid (Tauri prefers the AQL path), and JSON null is exported as empty/`null`
  from the grid's `—` glyph, so a literal `—` string would be treated as null. Nested JSON cells are no longer truncated in memory (the grid clips them).
* **Composition: Versions tab** (`GET …/versioned_composition/{uid}/revision_history`): version id, change type, committer, time, description.
* **Composition: FLAT paths panel.** *Show paths* (composition screen) lists every FLAT key of the open composition (sorted, filterable,
  click a row to copy it) with the AQL path of the Web Template node it writes to (`src/flat_paths.rs`, a port of `FlatPathPanel.vue` and
  `aqlPathsForFlatPaths`: `:0` occurrence indexes and `|attribute` suffixes are ignored, camelCase and Better's snake_case templates both
  work, keys such as `ctx/…` have no AQL path). The template is fetched once per composition and only while the panel is open. Hovering a
  row highlights the matching line of the FLAT tab and scrolls it into view (`flat_line_for_key`).

![Hovering a path row highlights its FLAT line](screenshots/paths-hover.png)

* **Horizontal scrolling for wide content.** The line viewers (composition JSON/FLAT, OPT XML, example composition, Request Inspector
  bodies) scroll sideways with the wheel's horizontal axis / Shift+wheel / a trackpad (`ListHorizontalSizingBehavior::Unconstrained`).
  GPUI sizes the scrollable width from one item, so `src/hscroll.rs` picks the widest line. Wide *tables* and the template tree rows
  still clip their cells with an ellipsis.

* **EHR: Directory.** The EHR detail has a *Directory* card: the FOLDER tree (`GET /ehr/{id}/directory`, 404 = "no directory"; items before
  subfolders, collapsible folders, `+`/`−` marks drawn from boxes rather than text glyphs). Clicking a COMPOSITION item opens it when it is in
  the EHR's loaded list. *Create directory* (`POST`), *Edit directory* (`PUT` with the shown version's `uid` as `If-Match`, so a changed
  directory answers 412/409 instead of being overwritten) and *Delete directory* (`DELETE ?version_uid=`, with confirmation) work on a form of
  nested folders and items (`+ Folder`, `+ Item`, `Remove`; items without an id are dropped; every FOLDER carries the mandatory
  `archetype_node_id`, only the root `archetype_details`). Each write re-reads the directory so the card shows what the server stored. Model and
  wire conversion are in `src/directory.rs` (a port of `DirectoryTree.vue` and `directoryEdit.ts`). *History* lists the directory's versions
  (`versioned_directory/revision_history`) and opens one read-only; *At time* takes a UTC date and time and shows the version that was current
  then (`GET …/directory?version_at_time=`); *Back to current* leaves the preview, which never affects editing (`src/directory_history.rs`).
  Not ported: picking compositions from a list when adding an item (type or paste the uid). Needs a server.
* **Composition: delete** with inline confirmation (`DELETE …/composition/{uid}`, uid as listed, like Tauri).
* **EHR: create** (`POST /ehr`, subject namespace + id, queryable/modifiable, optional custom id; the id is read from the `Location` header)
  **and delete.** Delete routes like Tauri: EHRBase `…/rest/admin/ehr/{id}` and FerroEHR `{api root}/admin/ehr/{id}` with the profile's
  admin credentials (falling back to the normal ones), anything else `DELETE /ehr/{id}`.
* **Templates: OPT (XML) tab** (`Accept: application/xml`), pretty-printed and syntax-highlighted with the same XML highlighter as the Request Inspector.

* **EHR: status view.** The EHR detail shows the current EHR_STATUS (`GET /ehr/{id}/ehr_status`; 404 = "no status", as in Tauri):
  status UID, subject id/namespace, queryable/modifiable and archetype node, with *Summary / JSON / History* tabs. *History* lists
  `GET /ehr/{id}/versioned_ehr_status/revision_history`; clicking a version loads `GET /ehr/{id}/ehr_status/{version_uid}`
  ("Viewing version …" with *Back to latest*).
* **EHR: status update.** *Edit status* (Summary tab, latest version) opens a form for queryable, modifiable and the subject
  namespace/id. Saving reads the current status, changes it, and `PUT`s `/ehr/{id}/ehr_status` with the current `uid` as `If-Match`
  (so a concurrent edit is rejected with 412/409 instead of overwritten); the card then shows the stored status. An unchanged subject
  is left untouched, a changed one is patched in place, and a subject needs both namespace and id.

* **Composition: state banner + restore (Better Platform only).** Opening a composition on a `better_platform` profile asks
  `GET {server root}/rest/v1/composition/{versioned uid}/meta`; a *Deleted* and/or *Not latest version* banner offers **Restore**
  (`PUT …/{latest uid}/restore`, then the composition reopens as the new version) or **View latest version**, and Delete is hidden
  for a deleted composition. Other server types have no such call and show no banner. Same URLs as the Tauri backend, which marks
  them "based on the Better 5.x spec, not verified against a live server" — and neither is this port (only the mock, which
  gained the routes plus `MOCK_NOAUTH=1`). This port has no deep links, and the composition list is AQL-based (which I expect not to list deleted
  compositions, unchecked), so the *Deleted* banner is only reachable here when the list is stale or the server still lists it.

* **EHR: Filters form, removable chips, search history.** *Filters* opens the structured form (EHR ID prefix, subject id, namespace,
  system id; modifiable / has compositions / has directory entries as Any-Yes-No toggles; "has compositions: No" isn't offered, as in
  Tauri) in the detail pane, seeded from the active criteria, with the folded-away shortcut-syntax table. *Apply* replaces the search-box
  text with the criteria and runs the same search as the box. Every criterion shows as a chip; clicking a chip removes it and searches
  again with the rest. *History* lists this session's last 10 searches typed in the box (in memory, newest first, like Tauri); a
  click runs one again.

* **AQL Runner: server-side stored queries.** *Stored (n)* lists the CDR's STORED_QUERY definitions (`GET /definition/query`, a bare
  array or `{ "queries": [...] }`); a click loads the definition (`GET /definition/query/{name}[/{version}]`, first entry if the server
  returns a version list), shows its AQL read-only and one input per `$param`, and *Execute* posts
  `POST /query/{name}[/{version}]` with `{ "query_parameters": { ... } }` (blank parameters are not sent). The result goes into the
  same grid as an ad-hoc query, so CSV/JSON export and Copy work. Pure parsing, `$param` detection and URL building are in
  `stored.rs` (unit-tested); tried only against `bench/mock-cdr.mjs` (two stored queries added).

* **EHR: contributions + Contribution viewer.** openEHR has no "list contributions" call, so (like the Tauri Contributions tab) the
  EHR detail's *Load contributions* rebuilds them: the revision histories of the EHR_STATUS, the DIRECTORY and every composition are
  fetched independently (a failing one is named in a warning), each version is resolved to its CONTRIBUTION via
  `GET …/version/{uid}` (at most 8 at a time) and versions sharing one are grouped into a row, newest first; versions the server gives
  no reference for stay single rows. Clicking a row opens the viewer (`GET /ehr/{id}/contribution/{uid}`: change type, committer, time,
  system id, description and the committed versions; *Open* jumps to a COMPOSITION of this EHR). Pure grouping/parsing is in
  `contributions.rs` (unit-tested); tried only against the mock (versions N of status, directory and compositions share contribution N).
  Above the rows, a bar chart of commits per UTC day (shown from two days up; hover a bar for its day and count) — `activity_by_day`.

![Contribution activity](screenshots/contrib-activity.png)

* **Templates: delete, retire, unretire.** Buttons in the template header with an inline confirmation, shown only where the server type
  supports them (same routing as the Tauri `delete_target`/`retire_target`, with the profile's admin credentials, falling back to the normal ones):
  delete on EHRBase (`DELETE {server root}/rest/admin/template/{id}`), FerroEHR (`{api root}/admin/template/{id}`) and Better
  (`{server root}/admin/rest/v1/templates/{id}`); retire/unretire on Better only (`PUT …/{id}/retire|unretire`). Refusals use the
  Tauri wording (e.g. 409 "still used by at least one composition"). After a delete the template list is re-read. Like Tauri, retire and
  unretire are both offered because the retired state isn't known. Demo data supports delete (in memory) only.
  Only tried against `bench/mock-cdr.mjs` (admin routes added; "IDCR - Problem List.v1" answers 409); the Better routes are unverified
  against a live server in the Tauri app too (OEH-132).

* **Templates: tags (Better Platform only).** The selected template's tags show as `name: v1, v2` chips
  (`GET {server root}/rest/v1/template/tags?templateId=…`). A filter box above the list takes the Tauri syntax (`&` ANDs criteria, `|` inside
  one means either, e.g. `ward:icu|ward:er & wound`; `parse_tag_filter` is a port of `parseTagFilter`) and narrows the list to the matching
  ids (`GET …/rest/v1/template?tags=…`, one `tags=` per criterion, 204 = nothing). Enter or *Filter* applies, Esc or *Clear* restores the full list.
  Other server types have no tags and show no box. Same URLs as the Tauri backend, which marks them unverified against a live server; this port
  was only tried against the mock (tags routes added with the same AND/OR semantics).

* **Templates: example composition + OPT metadata.** A third *Example* tab fetches an example composition (format JSON / XML / FLAT /
  STRUCTURED, detail required / medium / complete; defaults FLAT + medium like the Tauri composition form) with the Tauri `Accept`
  and URL rules (`…/definition/template/adl1.4/{id}/example?format=&detail_level=`; FerroEHR gets the spec FLAT media type; on Better a 404
  falls back to `{server root}/rest/v1/template/{id}/example`). The *OPT (XML)* tab gets a metadata panel parsed from the OPT's first
  `<description>` (`src/opt_meta.rs`, a port of `OptMetadata.vue` / PRD-0008): author, date, email, contributors, lifecycle (flagging values
  outside the openEHR vocabulary, e.g. `Initial`), purpose, and a *Technical details* toggle (MD5 checksums, semantic version, namespaces,
  other `other_details`). Input/output example types and the tree/FLAT-path views of the Tauri tab are not ported. Example needs a server (no demo data).
  Tried only against the mock (`MOCK_NO_STD_EXAMPLE=1` makes its standard endpoint 404 to exercise the Better fallback).
* **Templates: upload an OPT.** *Upload OPT* opens a panel with a file-path field (Enter uploads), a native *Choose file…* dialog and
  *Upload*: `POST /definition/template/adl1.4` as `application/xml`, then the template list is re-read and the open template reloaded.
  Like the Tauri flow (`useTemplateUpload.ts`): a template id (read from `<template_id><value>`, `src/template_upload.rs`) that is already
  listed, or a 409, asks *Replace the existing template?* first (not on FerroEHR/Better, which never silently replace); confirming
  replaces through EHRBase's admin `PUT /rest/admin/template/{id}` (admin credentials of the profile; the 401/403/404/422 explanations are
  ported). Other server types get a server-specific "can't overwrite" message instead of a guessed request. The `--server-type` flag exists so
  the vendor routes can be tried with `--server` against the mock.

In demo mode these operate on the in-memory data (and saved queries still go to the real config file, so run with `XDG_CONFIG_HOME` set to a scratch dir if you don't want that).
`bench/mock-cdr.mjs` gained revision history, EHR create/delete, composition delete and OPT XML so the flows can be tried without a CDR.

![Saved queries and export](screenshots/gpui-saved-queries-export.png)
![Composition versions](screenshots/gpui-composition-versions.png)
![New EHR](screenshots/gpui-new-ehr.png)
![Template OPT](screenshots/gpui-template-opt.png)
![EHR status](screenshots/gpui-ehr-status-network.png)
![EHR status history](screenshots/gpui-ehr-status-history.png)
![EHR status old version](screenshots/gpui-ehr-status-old-version.png)
![EHR status edit form](screenshots/gpui-ehr-status-edit-form.png)
![EHR status saved](screenshots/gpui-ehr-status-edit-saved.png)
![Deleted composition](screenshots/gpui-composition-deleted-restore.png)
![Restored](screenshots/gpui-composition-restored.png)
![FLAT paths panel](screenshots/gpui-flat-paths-panel.png)
![FLAT paths filtered](screenshots/gpui-flat-paths-filtered.png)
![Wide line clipped](screenshots/gpui-hscroll-clipped.png)
![Wide line scrolled](screenshots/gpui-hscroll-scrolled.png)
![Directory tree](screenshots/gpui-directory-tree.png)
![Directory edit](screenshots/gpui-directory-edit.png)
![Directory updated](screenshots/gpui-directory-updated.png)
![Directory history](screenshots/directory-history.png)
![Directory at time](screenshots/directory-at-time.png)
![No directory](screenshots/gpui-directory-none.png)
![Not latest](screenshots/gpui-composition-not-latest.png)
![Template retired](screenshots/gpui-template-retired.png)
![Template delete refused](screenshots/gpui-template-delete-refused.png)
![Template deleted](screenshots/gpui-template-deleted.png)
![Template tags](screenshots/gpui-template-tags.png)
![Template tag filter](screenshots/gpui-template-tag-filter.png)
![OPT metadata](screenshots/gpui-template-opt-technical.png)
![Template example](screenshots/gpui-template-example.png)
![Example via Better fallback](screenshots/gpui-template-example-better.png)
![EHR filters form](screenshots/gpui-ehr-filters-form.png)
![EHR filter chips](screenshots/gpui-ehr-filters-chips.png)
![EHR search history](screenshots/gpui-ehr-search-history.png)
![Stored query parameters](screenshots/gpui-stored-query-params.png)
![Stored query result](screenshots/gpui-stored-query-result.png)
![Contributions](screenshots/gpui-contributions-list.png)
![Contribution viewer](screenshots/gpui-contribution-viewer.png)
![Template upload: already exists](screenshots/gpui-template-upload-exists.png)
![Template overwritten](screenshots/gpui-template-upload-overwritten.png)
![Template uploaded](screenshots/gpui-template-upload-new.png)

## Terminology

The Terminology view (sidebar, between AQL Runner and Servers) queries a FHIR terminology server with the four operations of the Tauri tab:
Describe a Code (`CodeSystem/$lookup`), Expand a Value Set (`ValueSet/$expand`, with filter and presets), Validate Membership
(`$validate-code`) and Test Subsumption (`CodeSystem/$subsumes`). Picking a concept from an expansion opens it in Describe a Code.
Code system names (SNOMED-CT, LOINC, ICD-10, ...) map to their FHIR URIs. The server comes from `--terminology <url>`, else the active
profile's terminology URL, else the Settings value; requests carry no CDR credentials and work without a connected CDR.
Not ported: the multi-server registry of the Tauri app (one server at a time).

![Describe a code](screenshots/gpui-terminology-lookup.png)
![Expand a value set](screenshots/gpui-terminology-expand.png)
![Test subsumption](screenshots/gpui-terminology-subsumes.png)

### Not ported (still missing vs. the Tauri app)

the medblocks-ui generated composition form and Better's validate-without-saving call;
guided tours, What's New,
update notification, crash reporting; analytics consent dialog.

## Composition create / edit (FLAT)

EHR detail has **+ New composition**: pick a template, the example FLAT composition (`/example?format=FLAT`) is loaded into a text editor,
edit it and **Create** (or Ctrl+Enter). The composition screen has **Edit**, which loads the stored FLAT and saves it with `PUT` and
`If-Match`. Content types and the template-id header follow the server type (`src/comp_edit.rs`, unit-tested); the commit goes through the
Request Inspector. Invalid JSON and server errors (e.g. 412) are shown under the editor. Not ported: the generated form and server-side validation.

![New composition editor](screenshots/gpui-compose-create-editor.png)
![Composition created](screenshots/gpui-compose-created.png)

## Composition tree view

The composition screen opens on a **Tree** tab (next to JSON, FLAT and Versions): the structured composition as a collapsible tree with
child counts, RM type / archetype node id / name tags on every node, coloured leaf values and Expand all / Collapse all. Rows come from
`src/comp_tree.rs` (pure, unit-tested); the list is virtualised (`src/comp_tree_view.rs`).

![Composition tree](screenshots/gpui-composition-tree.png)
![Collapsed tree](screenshots/gpui-composition-tree-collapsed.png)

## Icons

The sidebar and the main action buttons use the Tauri app's line icons (`src/components/*Icon.vue`), copied as static SVGs into `assets/icons/`
and embedded in the binary (`src/icons.rs`: an `AssetSource` plus `icon(name, size, colour)`; `ibtn` is a button with a leading icon).
A unit test checks that every file is listed and every listed icon is embedded.

Buttons get their icon from their label (`icons::icon_for_label`, e.g. Edit → pencil, Delete → trash, Run → play, Refresh → refresh, Test → plug,
Save query → save, Export → download, Set default → star), so the same action has the same icon everywhere, as in the Tauri app. The dashboard's
stat cards carry the Tauri 40px tinted icon tile (EHRs, Compositions, Templates), "Connected Server" has the server icon, and profile tiles show
a star for the default and a check for the active server. The collapsed sidebar shows the openEHR Explorer logo mark (clicking it expands the
sidebar).

![Icons](screenshots/gpui-icons.png)
![Dashboard icons](screenshots/gpui-dashboard-icons.png)
![Logo on the rail](screenshots/gpui-rail-logo.png)

### Server profile tiles

Clicking a profile tile makes it the active server (the same as its **Use** button); the buttons inside a tile keep their own action.

![Server tiles](screenshots/gpui-servers-tiles.png)

## Sidebar collapse

**Ctrl/Cmd+B** or the **Collapse** toggle at the bottom of the sidebar folds it to a 56px icon rail (logo mark, nav icons, settings, status
dot) with hover labels, like the Tauri app. The choice is remembered across launches in `gpui-ui.json` next to the other config files
(`src/ui_state.rs`); the sidebar itself is `src/sidebar_view.rs`.

![Collapsed sidebar](screenshots/gpui-sidebar-rail.png)
![Expanded sidebar](screenshots/gpui-sidebar-expanded.png)

## Command palette

**Ctrl/Cmd+K** opens the palette: type to filter (the Tauri matcher: prefix, word-start, substring and subsequence scores; every word must
match the label or a keyword), Up/Down to move, Enter to run, Esc to close. Commands: go to any screen, search EHRs, open an EHR or template
by ID, new composition from a template, run a saved query, switch server, add server, test the connection, toggle the sidebar, toggle or clear
the Request Inspector, open the documentation. Commands that need a value turn the input into a prompt (Backspace on an empty one goes back);
"Run saved query", "Switch server" and "New composition" turn it into a filterable list. The list and matcher are `src/palette.rs`
(unit-tested), the overlay is `src/palette_view.rs`. Not ported: the tour, What's New and update commands, which belong to the skipped
shell features.

![Command palette](screenshots/gpui-palette.png)
![Template pick](screenshots/gpui-palette-pick.png)


## Keyboard shortcuts and hints

The top of the sidebar has a **Search or run…** entry (a search icon on the rail) that opens the palette and shows its chord. Global
shortcuts, handled in one place (`src/shortcuts.rs`, unit-tested): **Ctrl/Cmd+K** palette, **Ctrl/Cmd+1…6** the sidebar entries in order,
**Ctrl/Cmd+,** Settings, **Ctrl/Cmd+B** sidebar, **Ctrl/Cmd+Shift+I** Request Inspector, **Ctrl/Cmd+Shift+D** documentation. Holding Ctrl
(Cmd on macOS) shows the chord of each sidebar entry as a key chip (just the key on the rail), so they can be discovered without a menu.

![Shortcut hints](screenshots/gpui-shortcut-hints.png)
![Shortcut hints on the rail](screenshots/gpui-shortcut-hints-rail.png)
