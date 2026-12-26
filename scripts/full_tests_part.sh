#!/bin/bash
# Runs the tests of one part of the run of every test:
# scripts/full_tests_part.sh <part> <log>
# scripts/full_tests_part.sh --show <part>    prints the filters of the part and runs nothing
# scripts/full_tests_part.sh --parts          prints the parts, as the list of a workflow
# scripts/full_tests_part.sh --logs           prints the names of the logs of the parts
#
# The workflow `Full tests` asks this script which parts there are, so a part that is added
# here runs and is reported without a change there.
#
# The tests are split by how long they take, not by chance. A few tests of the renderer
# take most of the time on the software driver: the 20 tests of the light probes take 59 %
# of it, the longest 25 minutes (measured on 26 December 2026, #1419). A split by the hash of
# the name put nearly all of them into one part, which then did not end.
#
# So the slow groups below are given to the parts by name, and the parts in OTHERS share every
# other test by the hash of its name. A test is in the first slow group that names it, so
# every test runs in exactly one part, also one that is new or renamed. CONTRIBUTING.md,
# section 7.7, has the times of the parts and says when to change this split.
set -uo pipefail

FEATURES='binary_id(=vibe-engine::render_features)'
# One slow group for each part, by the modules of the tests of `render_features`. The last one
# takes the modules of the light probes that no group before it names.
SLOW=(
  'test(/^probe_material::/)'
  'test(/^probe_(exposure|small_moves)::/)'
  'test(/^(probe_volumes|camera_lens)::/)'
  'test(/^probe_/)'
)
# The parts that share the other tests. Part 1 has the largest slow group and takes none.
OTHERS=(2 3 4)

case ${1:-} in
  --parts)
    seq -s , 1 "${#SLOW[@]}" | sed 's/.*/[&]/'
    exit 0
    ;;
  --logs)
    seq -f 'part-%g.log' -s ' ' 1 "${#SLOW[@]}"
    exit 0
    ;;
esac
show=no
if [ "${1:-}" = --show ]; then
  show=yes
  shift
fi
part=${1:?the number of the part}
log=${2:-}
if ! [[ $part =~ ^[0-9]+$ ]] || [ "$part" -lt 1 ] || [ "$part" -gt "${#SLOW[@]}" ]; then
  echo "There are parts 1 to ${#SLOW[@]}, and no part '$part'." >&2
  exit 2
fi

# Joins its arguments with " | ".
any_of() {
  local joined=$1
  shift
  for filter in "$@"; do
    joined+=" | $filter"
  done
  echo "$joined"
}

# The slow group of the part, without what a group before it names.
slow="$FEATURES & ${SLOW[part - 1]}"
if [ "$part" -gt 1 ]; then
  slow+=" & not ($(any_of "${SLOW[@]:0:part-1}"))"
fi
# Every test that no slow group names, and the share of this part of them.
others="not ($FEATURES & ($(any_of "${SLOW[@]}")))"
share=
for index in "${!OTHERS[@]}"; do
  if [ "${OTHERS[index]}" = "$part" ]; then
    share="hash:$((index + 1))/${#OTHERS[@]}"
  fi
done

if [ "$show" = yes ]; then
  echo "slow: $slow"
  if [ -n "$share" ]; then
    echo "others: $others"
    echo "share: $share"
  fi
  exit 0
fi

run() {
  "$(dirname "$0")/full_tests_run.sh" "$@"
}

run "the slow tests of part $part" "${log:?the log}" \
  cargo nextest run --all-features -E "$slow"
status=$?
# A step that was cut off has used the time of the job: the next one would only hide it.
if [ -z "$share" ] || [ "$status" = 124 ] || [ "$status" = 137 ]; then
  exit "$status"
fi
run "the other tests of part $part" "$log" \
  cargo nextest run --all-features -E "$others" --partition "$share"
other_status=$?
if [ "$status" = 0 ]; then
  status=$other_status
fi
exit "$status"
