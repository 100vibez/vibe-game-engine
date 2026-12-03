#!/bin/bash
# Installs Ubuntu packages in CI: scripts/ci_packages.sh <package>...
#
# The package server is sometimes extremely slow (13 minutes for 37 MB). A new
# connection is usually fast, so each try has a time limit. What was already
# downloaded is kept.
set -u

for attempt in 1 2 3; do
  if sudo timeout 60 apt-get update -q &&
    sudo timeout 120 apt-get install -q -y --download-only "$@"; then
    # Not limited: stopping it half way would leave broken packages.
    exec sudo apt-get install -q -y "$@"
  fi
  echo "Try $attempt to download the packages failed or took too long." >&2
done
exit 1
