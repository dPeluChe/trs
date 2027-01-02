#!/bin/bash
# Stops a release before it builds anything when its tag is not the version in
# Cargo.toml (trs upgrade would install a trs that says another one), or its
# commit is not in main.
# Usage: scripts/check-tag.sh vX.Y.Z

set -euo pipefail
cd "$(dirname "$0")/.."

tag="${1:-}"
version=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)

if [ "$tag" != "v$version" ]; then
  echo "::error::the tag is '$tag' and Cargo.toml says $version"
  exit 1
fi
if ! git merge-base --is-ancestor HEAD origin/main; then
  echo "::error::the commit of $tag is not in main"
  exit 1
fi
echo "$tag is the version in Cargo.toml, and its commit is in main"
