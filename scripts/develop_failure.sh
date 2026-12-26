#!/bin/bash
# Writes an issue about a push to develop whose checks failed: scripts/develop_failure.sh
#
# NEEDS holds the results of the jobs, as `toJSON(needs)` of the workflow gives them. One issue
# is open at a time: while it is, later pushes become comments on it. Needs `gh` with GH_TOKEN
# and GH_REPO, RUN_URL for the link to the run, and GITHUB_SHA.
set -euo pipefail

title="CI: the checks of develop fail"
failed=$(jq -r 'to_entries[] | select(.value.result == "failure") | "- `\(.key)`"' <<< "$NEEDS")
if [ -z "$failed" ]; then
  echo "No job failed."
  exit 0
fi

body="The checks of a push to develop failed: $RUN_URL

Commit: $GITHUB_SHA

Failed jobs of \`.github/workflows/ci.yml\`:

$failed

While develop fails, a new failure is hard to see. This comes before other work.

<!-- session -->"

number=$(gh issue list --state open --limit 200 --json number,title \
  --jq "[.[] | select(.title == \"$title\")][0].number // empty")
if [ -n "$number" ]; then
  gh issue comment "$number" --body "$body"
else
  gh issue create --title "$title" --label bug --label "area: process" --body "$body"
fi
