#!/bin/bash
# Writes the failed tests of a run of every test into an issue, or that the run was cut off:
# scripts/full_tests_failure.sh <log>
#
# One issue of each of the two titles is open at a time. While it is, later runs become
# comments on it. Needs `gh` with GH_TOKEN and GH_REPO, and RUN_URL for the link to the run.
# The log is written by scripts/full_tests_run.sh.
set -euo pipefail

log=$1
plain=$(mktemp)
trap 'rm -f "$plain"' EXIT
# Without colours, and without the time that GitHub puts before each line of a log.
sed -E $'s/\x1b\\[[0-9;]*m//g; s/^[0-9-]+T[0-9:.]+Z //' "$log" > "$plain" 2>/dev/null || true

# The step that was cut off, if one was, and its part of the log.
step=$(sed -n 's/^FULL-TESTS CUT OFF //p' "$plain" | tail -1)
part() {
  awk -v start="FULL-TESTS STEP $step" '$0 == start { on = 1 } on' "$plain"
}

# The tests that ended with one of the results in $1, once each, without times and counts.
tests() {
  sed -nE "s/^ *($1) +\[[^]]*\] +(\([^)]*\) +)?/- /p" | sort -u
}

# The failed tests. An interrupt ends the tests that still run: those did not fail.
failed=$(sed -E '/^ *SIGINT +\[/d; /^ *Cancelling due to interrupt/,/^ *Summary /{ /^ *SIG[A-Z]+ +\[/d; }' "$plain" |
  tests 'FAIL|TIMEOUT|SIG[A-Z]+|ABORT' | sed -n '1,50p')

# What was reached when the step was cut off: how many tests had ended, and which still ran.
reached() {
  local ended running
  ended=$(part | sed -nE 's/^ *(PASS|FAIL|TIMEOUT|ABORT|SIG(ABRT|SEGV|BUS|ILL|FPE)) +\[[^]]*\] +\( *([0-9]+)\/([0-9]+)\).*/\3 of \4/p' |
    sort -n | tail -1)
  if [ -z "$ended" ]; then
    ended=$(part | sed -nE 's/^ *Starting ([0-9]+) tests? across.*/0 of \1/p' | tail -1)
  fi
  if [ -z "$ended" ]; then
    echo "No test had started: it was still building."
    return
  fi
  echo "$ended tests had ended."
  # A test that was slow and has no result was running, if nextest was killed before it
  # could name the tests that it interrupted.
  running=$(
    {
      part | tests SIGINT
      comm -23 <(part | tests SLOW) <(part | tests 'PASS|FAIL|TIMEOUT|ABORT|SIG[A-Z]+')
    } | sort -u
  )
  echo
  echo "Still running:"
  echo
  echo "${running:-- none that the log names}"
}

if [ -n "$step" ]; then
  title="Full tests: a run on develop is cut off"
  what="was cut off before the limit of its job, in the step \"$step\""
else
  title="Full tests: tests fail on develop"
  what="failed"
fi

body=$(
  echo "The run of every test on develop $what: $RUN_URL"
  echo
  echo "Commit: ${GITHUB_SHA:-unknown}"
  echo
  if [ -n "$step" ]; then
    reached
    if [ -n "$failed" ]; then
      echo
      echo "Failed before that:"
      echo
      echo "$failed"
    fi
    echo
    echo "This commit was not fully tested, and the schedule does not run it again. To start a run of develop by hand:"
    echo
    echo '```bash'
    echo "gh workflow run full-tests.yml --ref develop"
    echo '```'
  else
    echo "${failed:-No test is named in the log: the build or the setup failed.}"
  fi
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
