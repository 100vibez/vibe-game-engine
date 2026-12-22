#!/bin/bash
# Runs one step of the run of every test, and stops it before the job reaches its limit:
# scripts/full_tests_run.sh <name of the step> <log> <command>...
#
# A job that its limit stops is cancelled at once and reports nothing. This stops the command
# at FULL_TESTS_END (seconds since 1970) instead, so the step fails while there is time to
# report. The output is added to the log, between lines that scripts/full_tests_failure.sh
# reads. An interrupt makes nextest name the tests that still run.
set -uo pipefail

name=$1
log=$2
shift 2

left=$((${FULL_TESTS_END:?} - $(date +%s)))
if [ "$left" -lt 1 ]; then
  left=1
fi

echo "FULL-TESTS STEP $name" | tee -a "$log"
# `timeout` interrupts its child and then the whole group. A second interrupt makes nextest kill
# its tests without naming them, so its child is a shell, and nextest gets only the one.
timeout --signal=INT --kill-after=30 "$left" bash -c '"$@"; exit "$?"' bash "$@" 2>&1 |
  tee -a "$log"
status=${PIPESTATUS[0]}

# 124: stopped by the interrupt. 137: it did not end on that, and was killed.
case $status in
  0) result=PASSED ;;
  124 | 137) result="CUT OFF" ;;
  *) result=FAILED ;;
esac
echo "FULL-TESTS $result $name" | tee -a "$log"
exit "$status"
