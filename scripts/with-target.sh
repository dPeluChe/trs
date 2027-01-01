#!/usr/bin/env bash
# Runs a command with the one target/ that every git worktree of this repo shares.
#
# Usage: scripts/with-target.sh <command that builds or tests>
#   scripts/with-target.sh cargo test --test cli_trim
#   scripts/with-target.sh repokit gate
#
# It is the target/ of the main checkout (a second one takes about 3 GB). In a
# linked worktree it also sets 4 jobs and 4 test threads, unless the environment
# says otherwise.
#
# Cargo takes the crate of every worktree for the same one and goes by file
# dates, so after a build in one it can run its tests in another. Here commands
# take turns, and when the last one was in another worktree the sources count as
# new. Plain cargo in a worktree is safe too: it builds a target/ of its own.

set -euo pipefail
[ $# -gt 0 ] || { sed -n '2,/^$/p' "$0" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

# Inside another with-target.sh of this worktree: it has the lock.
[ "${WITH_TARGET_ROOT:-}" != "$ROOT" ] || exec "$@"

if [ "$1" = --have-lock ]; then
  shift
  LAST="$CARGO_TARGET_DIR/.with-target.last"
  if [ "$(cat "$LAST" 2>/dev/null)" != "$ROOT" ]; then
    (cd "$ROOT" && git ls-files -coz --exclude-standard src tests Cargo.toml | xargs -0 touch -c)
    echo "$ROOT" >"$LAST"
  fi
  export WITH_TARGET_ROOT="$ROOT"
  exec "$@"
fi

COMMON=$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir)
if [ "$COMMON" != "$(git -C "$ROOT" rev-parse --path-format=absolute --git-dir)" ]; then
  export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" RUST_TEST_THREADS="${RUST_TEST_THREADS:-4}"
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${COMMON%/.git}/target}"
mkdir -p "$CARGO_TARGET_DIR"

LOCK="$CARGO_TARGET_DIR/.with-target.lock"
AGAIN=(bash "$ROOT/scripts/with-target.sh" --have-lock "$@")
if command -v lockf >/dev/null; then
  TRY=(lockf -k -s -t 0) WAIT=(lockf -k)
elif command -v flock >/dev/null; then
  TRY=(flock -n) WAIT=(flock -o)
else
  exec "${AGAIN[@]}" # Git Bash has neither
fi
"${TRY[@]}" "$LOCK" true ||
  echo "with-target: waiting for the command in $(cat "$CARGO_TARGET_DIR/.with-target.last" 2>/dev/null)" >&2
exec "${WAIT[@]}" "$LOCK" "${AGAIN[@]}"
