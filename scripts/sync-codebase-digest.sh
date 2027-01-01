#!/usr/bin/env bash
# Regenerate docs/development/codebase-digest.md with a fresh `trs ingest`.
#
# Run this before tagging a release, or any time src/ has moved
# significantly since the last digest. The committed digest is
# meant to be an up-to-date, drop-in context primer for any AI
# agent working on this repo: if it drifts too far from HEAD,
# the digest loses its point.
#
# Usage:
#   ./scripts/sync-codebase-digest.sh
#
# Uses the trs whose version is the one in Cargo.toml: the build in target/
# first, then the one in PATH. An older binary would write an older digest.

set -euo pipefail
cd "$(dirname "$0")/.."

DIGEST="docs/development/codebase-digest.md"

WANT=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
BUILD="${CARGO_TARGET_DIR:-target}"
TRS=""
for candidate in "$BUILD/release/trs" "$BUILD/debug/trs" trs; do
  command -v "$candidate" >/dev/null 2>&1 || continue
  version=$("$candidate" --version)
  if [[ "${version%%$'\n'*}" == "trs $WANT" ]]; then
    TRS="$candidate"
    break
  fi
done
if [[ -z "$TRS" ]]; then
  echo "no trs $WANT found in $BUILD/ or PATH. Build it first: cargo build" >&2
  exit 1
fi

"$TRS" ingest --budget 128k -o "$DIGEST"

if git diff --quiet -- "$DIGEST"; then
  echo "codebase-digest is already up to date."
else
  echo "codebase-digest regenerated. Diff follows:"
  git --no-pager diff --stat -- "$DIGEST"
  echo
  echo "Commit the change if the update looks right."
fi
