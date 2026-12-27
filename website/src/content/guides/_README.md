# Guides

One Markdown file per guide. The file name is the URL: `aql-basics.md` becomes
`/guides/aql-basics.html`. Files starting with `_` are ignored. Subfolders are not supported:
the build stops if a guide is in one.

```yaml
---
title: "Required, unique"
description: "Required, unique; used on the overview page, social cards and in the RSS feed"
pubDate: 2026-12-26
updatedDate: 2027-01-05 # optional
tags: ["AQL"] # optional; use "News" for announcements
image: "assets/my-card.png" # optional social card, path under website/public (1200x630)
draft: true # optional; drafts show in `npm run dev` only
---
```

Publishing needs no other step: the overview page, sitemap, RSS feed, `llms.txt`
and `llms-full.txt` are generated at build time (ADR-0043).
