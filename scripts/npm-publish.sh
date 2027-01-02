#!/bin/bash
# Publishes the npm packages of a release: the five platforms, and when npm serves
# them all, the base package that asks for them. Too soon, an install gets a trs
# with no binary. It can run again: what npm already has is skipped.
# Usage: scripts/npm-publish.sh X.Y.Z   (after scripts/sync-version.sh X.Y.Z)

set -euo pipefail
cd "$(dirname "$0")/../npm"

version="$1"
tries=30

name_in() {
  sed -n 's/^  "name": "\(.*\)",$/\1/p' "$1/package.json"
}

served() {
  [ "$(npm view --prefer-online "$1@$version" version 2>/dev/null)" = "$version" ]
}

publish() {
  local dir="$1" name="$2"
  if served "$name"; then
    echo "$name@$version is already published"
    return
  fi
  echo "Publishing $name@$version"
  # Trusted Publishing: npm takes the job's OIDC token, and --provenance signs
  # that this workflow built the package at this commit.
  (cd "$dir" && npm publish --access public --provenance)
}

names=()
failed=""
for dir in platforms/*/; do
  name=$(name_in "$dir")
  names+=("$name")
  publish "$dir" "$name" || failed="$failed $name"
done
if [ -n "$failed" ]; then
  echo "::error::npm did not publish:$failed"
  exit 1
fi

for name in "${names[@]}"; do
  until served "$name"; do
    tries=$((tries - 1))
    if [ "$tries" -le 0 ]; then
      echo "::error::npm does not serve $name@$version yet, so the base package waits: run this job again"
      exit 1
    fi
    sleep "${NPM_PAUSE:-10}"
  done
done
publish . "$(name_in .)"
