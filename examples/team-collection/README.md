# Example: a team query collection

A query collection that lives in git, so everyone on the team runs the same AQL.

[![Open in openEHR Explorer](https://openehr-explorer.dev/badge/open-in-explorer.png)](https://openehr-explorer.dev/open.html?action=open-collection&url=https%3A%2F%2Fgithub.com%2Fplatzhersh%2Fopenehr-explorer%2Ftree%2Fmain%2Fexamples%2Fteam-collection&src=readme)

Click the badge. openEHR Explorer opens, shows what it would import, and adds the queries to your saved queries after you confirm. No server is included: pick your own server profile, then run a query.

## Files

| File                    | Purpose                                                         |
| ----------------------- | --------------------------------------------------------------- |
| `openehr-explorer.json` | The collection: `{ "name", "queries": [{ "name", "query" }] }`. |
| `.gitignore`            | Keeps exports and local `.env` files out of the repo.           |

## Use it for your own team

The badge fetches the file from GitHub without signing in, so the collection must be readable without authentication (for example a public repository). Private repositories are not supported.

1. Copy this folder into your repo (or put `openehr-explorer.json` at its root).
2. Edit the queries, or save queries in the AQL Runner and use **Export** to write the file.
3. Replace the badge link's `url` with your repo URL (URL-encoded). A GitHub repo URL loads `openehr-explorer.json` from its root; `.../tree/<branch>/<folder>` loads it from that folder. `src=readme` is free to change (see the docs for the accepted tags).

See [Working as a team](https://openehr-explorer.dev/docs.html#team-workflow).
