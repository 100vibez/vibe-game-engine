#!/bin/bash
# Writes the failed tests of a run of every test into an issue:
# scripts/full_tests_failure.sh <log>
#
# One issue is open at a time. While it is, later failures become comments on it. Needs `gh`
# with GH_TOKEN and GH_REPO, and RUN_URL for the link to the run.
set -euo pipefail

title="Full tests: tests fail on develop"
log=$1

# The lines of failed tests, once each, without colours and times.
failed=$(sed 's/\x1b\[[0-9;]*m//g' "$log" 2>/dev/null |
  sed -nE 's/^ *(FAIL|TIMEOUT|SIG[A-Z]+|ABORT) \[[^]]*\] +(\([^)]*\) +)?/- /p' | sort -u | head -50 || true)

body=$(
  echo "The run of every test on develop failed: $RUN_URL"
  echo
  echo "Commit: ${GITHUB_SHA:-unknown}"
  echo
  echo "${failed:-No test is named in the log: the build or the setup failed.}"
  echo
  echo "<!-- session -->"
)

number=$(gh issue list --state open --limit 200 --json number,title \
  --jq "[.[] | select(.title == \"$title\")][0].number // empty")
if [ -n "$number" ]; then
  gh issue comment "$number" --body "$body"
else
  gh issue create --title "$title" --label bug --label "area: process" --body "$body"
fi
