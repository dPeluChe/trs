#!/usr/bin/env bash
# cargo, safe to run from several git worktrees of this repo.
#
# Usage: scripts/cargo.sh <what you would give cargo>
#   scripts/cargo.sh test --test cli_trim
#
# In a linked worktree, target/ becomes a link to the one of the main checkout
# (a second one takes about 3 GB), with 4 jobs and 4 test threads unless the
# environment says otherwise. In the main checkout it is plain cargo.
#
# Cargo takes the crate of every worktree for the same one and goes by file
# dates, so after a build in one it can run its tests in another. Here runs take
# turns, and when the last one was in another worktree the sources count as new.
# That only works if every worktree builds through this script.

set -euo pipefail
cd "$(dirname "$0")/.."
TARGET="${CARGO_TARGET_DIR:-target}"
LAST="$TARGET/.cargo-sh.last"

if [ "${1:-}" = --have-lock ]; then
  shift
  if [ "$(cat "$LAST" 2>/dev/null)" != "$PWD" ]; then
    git ls-files -coz --exclude-standard src tests Cargo.toml | xargs -0 touch -c
    echo "$PWD" >"$LAST"
  fi
  exec cargo "$@"
fi

COMMON=$(git rev-parse --path-format=absolute --git-common-dir)
if [ "$COMMON" != "$(git rev-parse --path-format=absolute --git-dir)" ]; then
  export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" RUST_TEST_THREADS="${RUST_TEST_THREADS:-4}"
  # Git Bash on Windows copies the folder where others make a link.
  case "$(uname -s)" in
    Darwin | Linux)
      if [ "$TARGET" = target ]; then
        mkdir -p "${COMMON%/.git}/target"
        if [ ! -e target ]; then
          ln -s "${COMMON%/.git}/target" target
        elif [ ! -L target ]; then
          echo "cargo.sh: target/ is a folder of its own here; delete it to share the one of the main checkout" >&2
        fi
      fi
      ;;
  esac
fi
mkdir -p "$TARGET"

LOCK="$TARGET/.cargo-sh.lock"
if command -v lockf >/dev/null; then
  TRY=(lockf -k -s -t 0) WAIT=(lockf -k)
elif command -v flock >/dev/null; then
  TRY=(flock -n) WAIT=(flock -o)
else
  exec bash "$PWD/scripts/cargo.sh" --have-lock "$@"
fi
"${TRY[@]}" "$LOCK" true || echo "cargo.sh: waiting for the run in $(cat "$LAST" 2>/dev/null)" >&2
exec "${WAIT[@]}" "$LOCK" bash "$PWD/scripts/cargo.sh" --have-lock "$@"
