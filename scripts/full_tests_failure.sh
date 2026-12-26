#!/bin/bash
# Writes an issue about a run of every test that failed or was cut off:
# scripts/full_tests_failure.sh <log of a part>...
#
# Give the log of every part of the run, also one that does not exist: a part without a log
# is reported. A run gives one issue. One issue of each title is open at a time: while it is,
# later runs become comments on it. Needs `gh` with GH_TOKEN and GH_REPO, and RUN_URL for the
# link to the run. The logs are written by scripts/full_tests_run.sh.
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
plain=$work/plain
found_failed=no
found_cut=no

# The tests that ended with one of the results in $1, once each, without times and counts.
tests() {
  sed -nE "s/^ *($1) +\[[^]]*\] +(\([^)]*\) +)?/- /p" | sort -u
}

# The failed tests of the log that it reads. An interrupt ends the tests that still run: those
# did not fail.
failed_tests() {
  sed -E '/^ *SIGINT +\[/d; /^ *Cancelling due to interrupt/,/^ *Summary /{ /^ *SIG[A-Z]+ +\[/d; }' |
    tests 'FAIL|TIMEOUT|SIG[A-Z]+|ABORT' | sed -n '1,50p'
}

# The log of the step $1 alone, to the mark of its end.
of_step() {
  from_step "$1" | awk 'NR > 1 && /^FULL-TESTS STEP / { exit } { print }'
}

# The log from the start of the step $1.
from_step() {
  awk -v start="FULL-TESTS STEP $1" '$0 == start { on = 1 } on' "$plain"
}

# What was reached in the step $1: how many tests had ended, and which still ran.
reached() {
  local ended running
  ended=$(from_step "$1" | sed -nE 's/^ *(PASS|FAIL|TIMEOUT|ABORT|SIG(ABRT|SEGV|BUS|ILL|FPE)) +\[[^]]*\] +\( *([0-9]+)\/([0-9]+)\).*/\3 of \4/p' |
    sort -n | tail -1)
  if [ -z "$ended" ]; then
    ended=$(from_step "$1" | sed -nE 's/^ *Starting ([0-9]+) tests? across.*/0 of \1/p' | tail -1)
  fi
  if [ -z "$ended" ]; then
    echo "No test had started: it was still building."
    return
  fi
  # Running were the tests that the interrupt ended, and, if nextest was killed before it
  # could name those, the slow ones without a result.
  running=$(
    {
      from_step "$1" | sed -n '/^ *Cancelling due to interrupt/,$p' | tests 'SIG[A-Z]+'
      comm -23 <(from_step "$1" | tests SLOW) \
        <(from_step "$1" | tests 'PASS|FAIL|TIMEOUT|ABORT|SIG[A-Z]+')
    } | sort -u
  )
  printf '%s tests had ended. Still running:\n\n%s\n' "$ended" \
    "${running:-- none that the log names}"
}

# Writes what the log $1 of a part says to the body, if the part failed or was cut off.
report_part() {
  local log=$1 part last failed step
  part=$(basename "$log" .log)
  if [ ! -s "$log" ]; then
    found_failed=yes
    printf '\n**%s** ended without a log: its setup failed, or it was cancelled.\n' "$part"
    return
  fi
  # Without colours, and without the time that GitHub puts before each line of a log.
  sed -E $'s/\x1b\\[[0-9;]*m//g; s/^[0-9-]+T[0-9:.]+Z //' "$log" > "$plain"
  failed=$(failed_tests < "$plain")
  # The last mark says how the last step ended. A step without an end was stopped with its job.
  last=$(sed -nE 's/^FULL-TESTS (STEP|CUT OFF|FAILED|PASSED) /\1|/p' "$plain" | tail -1)
  case $last in
    "CUT OFF|"* | "STEP|"*)
      found_cut=yes
      printf '\n**%s** was cut off in the step "%s". ' "$part" "${last#*|}"
      reached "${last#*|}"
      ;;
  esac
  # A part runs several steps, and a later one can pass after one that failed. A step that
  # failed without the name of a test did not come to its tests.
  while IFS= read -r step; do
    found_failed=yes
    if [ -z "$(of_step "$step" | failed_tests)" ]; then
      printf '\n**%s** failed in the step "%s", and its log names no failed test: the build failed, or the step found no test to run.\n' \
        "$part" "$step"
    fi
  done < <(sed -nE 's/^FULL-TESTS FAILED //p' "$plain")
  if [ -n "$failed" ]; then
    found_failed=yes
    printf '\n**%s**, failed tests:\n\n%s\n' "$part" "$failed"
  fi
}

for log in "$@"; do
  report_part "$log" >> "$work/parts"
done

# Failed tests come first: the issue about a run is called cut off if that is all it was.
if [ "$found_failed" = no ] && [ "$found_cut" = yes ]; then
  title="Full tests: a run on develop is cut off"
  what="was cut off before the limit of its job"
else
  title="Full tests: tests fail on develop"
  what="failed"
fi

body=$(
  echo "The run of every test on develop $what: $RUN_URL"
  echo
  echo "Commit: ${GITHUB_SHA:-unknown}"
  if [ -s "$work/parts" ]; then
    cat "$work/parts"
  else
    echo
    echo "Its logs name no failed test: see the run."
  fi
  if [ "$found_cut" = yes ]; then
    echo
    echo "This commit was not fully tested, and the schedule may not run it again. To start a run of develop by hand:"
    echo
    echo '```bash'
    echo "gh workflow run full-tests.yml --ref develop"
    echo '```'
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
