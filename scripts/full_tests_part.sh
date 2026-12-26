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
# take most of the time on the software driver: the 51 tests of the light probes and of the
# lens take about 64 % of it, and the longest takes 14 to 21 minutes, by the runner (runs
# 51879583971 and 51883588988 of 26 December 2026, #1419). A split by the hash of the name
# put most of them into one part, which then did not end.
#
# So each part has a slow group, given to it by name below, and the parts in OTHERS share
# every other test by the hash of its name. A test is in the first slow group that names it,
# so every test runs in exactly one part, also one that is new or renamed. CONTRIBUTING.md,
# section 7.7, has the times of the parts and says when to change this split.
set -uo pipefail

FEATURES='binary_id(=vibe-engine::render_features)'
# One slow group for each part, by the modules of the tests of `render_features`. The fifth one
# takes the modules `probe_*` that no group before it names.
SLOW=(
  'test(/^probe_material::/)'
  'test(/^(probe_exposure|probe_small_moves|glowing_shapes)::/)'
  'test(/^camera_lens::/)'
  'test(/^probe_material_volumes::|^text_in_world::motion::.*_from_every_start$/)'
  'test(/^probe_/)'
  'test(/^(light_over_time::|glow_at_the_edge::|even_light_limits::req_rnd_105_steps_stay_small)/)'
  'test(/^(even_light|glowing_bulbs|light_before_the_picture)::/)'
  'test(/^even_light_limits::/)'
)
parts=${#SLOW[@]}
# The parts that share the other tests. Part 1 takes none: its group has the longest tests.
# Parts 6 and 7 take none: their groups, tests of bounced light that changes evenly, take
# longer still. A part must stay under 40 minutes on a slow runner too: the tests of
# part 1 took 13 minutes on one and 23 on another (runs 51921314847 and 51928506937).
OTHERS=(2 3 4 5 8)
# The part that runs the editor's window test.
WINDOW=5

case ${1:-} in
  --parts)
    seq -s , 1 "$parts" | sed 's/.*/[&]/'
    exit 0
    ;;
  --logs)
    seq -f 'part-%g.log' -s ' ' 1 "$parts"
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
if ! [[ $part =~ ^[0-9]+$ ]] || [ "$part" -lt 1 ] || [ "$part" -gt "$parts" ]; then
  echo "There are parts 1 to $parts, and no part '$part'." >&2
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
  if [ "$part" = "$WINDOW" ]; then
    echo "and the editor's window test"
  fi
  exit 0
fi

run() {
  "$(dirname "$0")/full_tests_run.sh" "$@"
}

# Runs a step unless one before it was cut off, which has used the time of the job: a later
# step would only hide it. The part fails if a step fails.
status=0
step() {
  if [ "$status" = 124 ] || [ "$status" = 137 ]; then
    return
  fi
  run "$@"
  local ended=$?
  if [ "$status" = 0 ] || [ "$ended" = 124 ] || [ "$ended" = 137 ]; then
    status=$ended
  fi
}

step "the slow tests of part $part" "${log:?the log}" \
  cargo nextest run --all-features -E "$slow"
if [ -n "$share" ]; then
  step "the other tests of part $part" "$log" \
    cargo nextest run --all-features -E "$others" --partition "$share"
fi
# The editor's window test (REQ-EDITOR-005) is reported as ignored without a display. It gets
# a virtual one here, so that no other test sees a display. The build is that of the steps
# before: selecting the package would build again.
if [ "$part" = "$WINDOW" ]; then
  step "editor window test" "$log" \
    xvfb-run -a cargo nextest run --all-features -E 'package(vibe-editor) & binary(=window)'
fi
exit "$status"
