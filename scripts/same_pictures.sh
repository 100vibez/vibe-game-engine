#!/usr/bin/env bash
# Shows that the working copy draws the same pictures as a commit (REQ-RND-031).
#
#   scripts/same_pictures.sh                    compare with origin/develop, every byte equal
#   scripts/same_pictures.sh <commit>           compare with another commit
#   scripts/same_pictures.sh <commit> --shader  allow 1 of 255, for a change of a shader
#
# The commit is checked out into target/same/source and built there with its own version of
# the tool, so both sides have to contain `vibe-benchmark pictures`. Intel Sponza is in
# the set when `python3 scripts/fetch_sponza.py` has fetched it, or VIBE_SPONZA names it.
set -euo pipefail

base="${1:-origin/develop}"
limit="${2:-}"
root="$(git rev-parse --show-toplevel)"
out="$root/target/same"
source="$out/source"

# The checkout of the other commit has no fetched scene, so both sides are told where it is.
fetched="$root/external/sponza/main_sponza/NewSponza_Main_glTF_003.gltf"
if [ -z "${VIBE_SPONZA:-}" ] && [ -f "$fetched" ]; then
    export VIBE_SPONZA="$fetched"
fi

commit="$(git -C "$root" rev-parse --verify "$base^{commit}")"
if [ -d "$source" ]; then
    git -C "$root" worktree remove --force "$source"
fi
mkdir -p "$out"
git -C "$root" worktree add --detach "$source" "$commit" >/dev/null
# The checkout is a copy that this script made, so removing it loses nothing.
trap 'git -C "$root" worktree remove --force "$source"' EXIT

echo "Before: $commit"
rm -rf "$out/before" "$out/after"
(cd "$source" && CARGO_TARGET_DIR="$out/build" \
    cargo run --quiet --release -p vibe-benchmark -- pictures "$out/before" >/dev/null)
echo "After: the working copy"
(cd "$root" && cargo run --quiet --release -p vibe-benchmark -- pictures "$out/after" >/dev/null)
# shellcheck disable=SC2086
(cd "$root" && cargo run --quiet --release -p vibe-benchmark -- same "$out/before" "$out/after" $limit)
