#!/bin/bash
# Installs Ubuntu packages in CI: scripts/ci_packages.sh <package>...
#
# The package server is sometimes extremely slow (13 minutes for 37 MB). A new
# connection is usually fast, so each try has a time limit. What was already
# downloaded is kept.
#
# Some runners start with no source for the Ubuntu archive: `apt-get update`
# reads only packages.microsoft.com and no Ubuntu package can be found (#371).
# Then the archive is added as a source before the packages are downloaded.
set -u

# Adds archive.ubuntu.com as a source when no Ubuntu archive is listed.
add_ubuntu_sources() {
  if apt-cache policy | grep -q 'archive\.ubuntu\.com'; then
    return 0
  fi
  local release
  release=$(. /etc/os-release && echo "${VERSION_CODENAME:-}")
  if [ -z "$release" ]; then
    echo "The package sources have no Ubuntu archive and the release is unknown." >&2
    return 1
  fi
  # The name of the key file has changed between releases.
  local key signed_by=""
  for key in /usr/share/keyrings/ubuntu-archive-keyring.gpg /usr/share/keyrings/ubuntu-archive-keyring.pgp; do
    if [ -f "$key" ]; then
      signed_by="Signed-By: $key"
      break
    fi
  done
  echo "The package sources have no Ubuntu archive; adding archive.ubuntu.com for $release." >&2
  local stanza
  {
    for stanza in "http://archive.ubuntu.com/ubuntu|$release $release-updates" \
      "http://security.ubuntu.com/ubuntu|$release-security"; do
      printf 'Types: deb\nURIs: %s\nSuites: %s\n' "${stanza%%|*}" "${stanza#*|}"
      printf 'Components: main restricted universe multiverse\n'
      if [ -n "$signed_by" ]; then printf '%s\n' "$signed_by"; fi
      printf '\n'
    done
  } | sudo tee /etc/apt/sources.list.d/ci-ubuntu-archive.sources >/dev/null
  sudo timeout 60 apt-get update -q
}

for attempt in 1 2 3; do
  if sudo timeout 60 apt-get update -q &&
    add_ubuntu_sources &&
    sudo timeout 120 apt-get install -q -y --download-only "$@"; then
    # Not limited: stopping it half way would leave broken packages.
    exec sudo apt-get install -q -y "$@"
  fi
  echo "Try $attempt to download the packages failed or took too long." >&2
done
exit 1
