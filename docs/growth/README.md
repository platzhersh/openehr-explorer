# Growth loops: monthly note

Explorer has no accounts and analytics are opt-in, so true k-factor cannot be measured (OEH-173). These proxies show which loop is working. Write one short note per month, newest first, in this file.

## Sources

| Signal | Where | Notes |
|---|---|---|
| GitHub stars | `scripts/growth-snapshot.sh` | Cumulative. Compare to last month. |
| Release downloads | `scripts/growth-snapshot.sh` | Sum of `download_count`; the daily history is on the `data` branch (`docs/downloads-history.json`). |
| Deep-link opens by `src` | Aptabase, event `deep_link_opened`, group by `src` | Opt-in users only, so read it as a ratio between loops, not a count. |
| Link confirm rate | Aptabase, `deep_link_applied` and `deep_link_dismissed` vs `deep_link_opened`, group by `src` | Shows which loop sends people who follow through. `deep_link_failed` counts broken links. |
| "How did you hear about us?" | Aptabase, event `heard_about_us`, group by `channel` | Asked once, only after consent. `other` holds a few typed words. |
| Web viewer visits and Install clicks | Not measured yet | The website has no analytics provider. Add a privacy-friendly counter (or use GitHub Pages/CDN logs) before relying on this one. |

## Template

```
### YYYY-MM
- Stars: N (+Δ) · Downloads: N (+Δ)
- Deep-link opens: badge N, share N, vendor-docs N, other N
- Heard about us: github N, openehr_forum N, openehr_tools N, vendor_docs N, …
- Shipped this month (loops): …
- Read: which loop brought in new users, and what to do next.
```

## Notes
