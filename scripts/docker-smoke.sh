#!/usr/bin/env bash
# docker-smoke.sh: Test trs installation on fresh Linux distributions.
#
# Usage:
#   ./scripts/docker-smoke.sh              # Test all distros
#   ./scripts/docker-smoke.sh ubuntu       # Test one distro
#   ./scripts/docker-smoke.sh --build      # Rebuild binary first (cargo build --release)
#   TRS_BINARY=./trs-linux-arm64 ./scripts/docker-smoke.sh   # Test a released binary
#
# Prerequisites: Docker running, python3. TRS_BINARY must be for this
# machine's architecture (arm64 on Apple silicon).
#
# How it works:
#   1. Builds the static linux binary via Docker (or uses an existing one)
#   2. Copies it into fresh containers for each distro
#   3. Runs `trs doctor --json` and validates the output
#
# PASS: no check failed. FAIL: one did, or trs did not run there. SKIP: Docker
# could not start the container (no image for this architecture, no network).
#
# This simulates what a real user gets after `npm install -g @dpeluche/trs`
# or downloading a prebuilt binary from GitHub Releases.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
# Docker runs the containers of the machine's own architecture.
case "$(uname -m)" in
    arm64 | aarch64) TARGET=aarch64-unknown-linux-musl ;;
    *) TARGET=x86_64-unknown-linux-musl ;;
esac
BINARY="${TRS_BINARY:-$PROJECT_DIR/target/$TARGET/release/trs}"
# Docker takes a relative path in -v for a volume name.
case "$BINARY" in /*) ;; *) BINARY="$PWD/$BINARY" ;; esac

DISTROS=(
    "ubuntu:22.04"
    "ubuntu:24.04"
    "debian:bookworm-slim"
    "alpine:3.19"
    "fedora:40"
    "archlinux:latest"
)

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

PASS=0
FAIL=0
SKIP=0

# ============================================================
# Build linux binary
# ============================================================

build_binary() {
    local rust
    rust=$(sed -n 's/^channel = "\(.*\)"/\1/p' "$PROJECT_DIR/rust-toolchain.toml")
    echo "Building the static linux binary via Docker..."
    docker run --rm \
        -v "$PROJECT_DIR":/src \
        -w /src \
        "rust:$rust-alpine" \
        sh -c "apk add --no-cache musl-dev && cargo build --release --locked --target $TARGET"
    echo ""
}

# ============================================================
# Run smoke test on one distro
# ============================================================

# The counts and the failed checks of a `doctor --json` document on stdin.
read_doctor() {
    python3 -c '
import json, sys
try:
    doc = json.load(sys.stdin)
    s = doc["summary"]
    print(s["pass"], s["total"], s["fail"], s["warn"])
except (ValueError, KeyError, TypeError):
    sys.exit(1)
for c in doc.get("checks", []):
    if c.get("status") == "fail":
        print("    ! {}: {}".format(c.get("name"), c.get("detail")))
'
}

test_distro() {
    local image="$1"

    # Pick the right package manager for installing git
    local install_git
    case "$image" in
        ubuntu*|debian*)  install_git="apt-get update -qq && apt-get install -y -qq git" ;;
        alpine*)          install_git="apk add --no-cache git" ;;
        fedora*)          install_git="dnf install -y -q git" ;;
        archlinux*)       install_git="pacman -Sy --noconfirm git" ;;
        *)                install_git="true" ;;
    esac

    printf "  %-25s " "$image"

    # `doctor --json` exits 1 when a check fails, so its status is not the answer.
    local output errors code=0
    errors=$(mktemp)
    output=$(docker run --rm \
        -v "$BINARY":/usr/local/bin/trs:ro \
        "$image" \
        sh -c "{ $install_git; } >/dev/null 2>&1; trs doctor --json" 2>"$errors") || code=$?
    local why
    why=$(tail -1 "$errors") # before it, Docker reports the download
    rm -f "$errors"

    local report
    if report=$(read_doctor <<<"$output"); then
        local pass total fail warn
        read -r pass total fail warn <<<"$(head -1 <<<"$report")"
        if [ "$fail" -gt 0 ]; then
            printf '%bFAIL%b: %s/%s passed, %s failed\n' "$RED" "$NC" "$pass" "$total" "$fail"
            tail -n +2 <<<"$report"
            FAIL=$((FAIL + 1))
        elif [ "$warn" -gt 0 ]; then
            printf '%bWARN%b: %s passed, %s warnings\n' "$YELLOW" "$NC" "$pass" "$warn"
            PASS=$((PASS + 1)) # Warnings are acceptable
        else
            printf '%bPASS%b: %s/%s checks passed\n' "$GREEN" "$NC" "$pass" "$total"
            PASS=$((PASS + 1))
        fi
    elif [ "$code" -eq 125 ]; then
        # Docker's own error: nothing ran.
        printf '%bSKIP%b: no container: %s\n' "$YELLOW" "$NC" "$why"
        SKIP=$((SKIP + 1))
    else
        printf '%bFAIL%b: trs did not run (exit %s): %s\n' "$RED" "$NC" "$code" "$why"
        FAIL=$((FAIL + 1))
    fi
}

# ============================================================
# Main
# ============================================================

echo "trs smoke test: cross-platform validation"
echo ""

# Handle args
FILTER=""
DO_BUILD=false
for arg in "$@"; do
    case "$arg" in
        --build) DO_BUILD=true ;;
        *)       FILTER="$arg" ;;
    esac
done

# Check Docker
if ! docker info >/dev/null 2>&1; then
    echo "Error: Docker is not running"
    exit 1
fi

# Build binary if needed
if [ "$DO_BUILD" = true ] || [ ! -f "$BINARY" ]; then
    build_binary
fi

if [ ! -f "$BINARY" ]; then
    echo "Error: Binary not found at $BINARY"
    echo "Run with --build to compile, or build manually:"
    echo "  cross build --release --target $TARGET"
    exit 1
fi

echo "Binary: $BINARY"
echo "Size: $(du -h "$BINARY" | cut -f1)"
echo ""
echo "Results:"

for distro in "${DISTROS[@]}"; do
    if [ -n "$FILTER" ] && [[ "$distro" != *"$FILTER"* ]]; then
        continue
    fi
    test_distro "$distro"
done

echo ""
echo "Summary: $PASS passed, $FAIL failed, $SKIP skipped"

if [ "$FAIL" -gt 0 ]; then
    exit 1
fi
