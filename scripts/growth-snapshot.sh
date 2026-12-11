#!/usr/bin/env bash
# Prints this month's GitHub numbers for docs/growth/README.md: stars and total
# release downloads. Aptabase numbers (deep_link_opened by src, heard_about_us
# by channel) are read from the Aptabase dashboard by hand.
set -euo pipefail

REPO="${REPO:-platzhersh/openehr-explorer}"

stars=$(gh api "repos/${REPO}" --jq '.stargazers_count')
downloads=$(gh api "repos/${REPO}/releases" --paginate --jq '.[].assets[].download_count' \
  | awk '{s+=$1} END {print s+0}')

printf '### %s\n- Stars: %s · Downloads: %s\n' "$(date -u +%Y-%m)" "$stars" "$downloads"
