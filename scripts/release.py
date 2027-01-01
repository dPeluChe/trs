#!/usr/bin/env python3
"""The mechanical parts of a release, before the PR and after the tag.

    scripts/release.py prepare X.Y.Z      on a branch: version, docs, changelog, digest, comparison
    scripts/release.py verify [X.Y.Z]     after the tag: what people can install now
    scripts/release.py verify --docker    the same, and on Linux in containers

prepare changes files and commits nothing. It can run again on the same version,
for example after a fix. Most of its time is the release build.

verify reads GitHub, npm and usetrs.dev and installs trs in a temporary folder, in
a few seconds. What still shows the last version is asked again for --wait seconds.
--docker leaves the images it needed on the disk.
Needs gh, npm, curl and (prepare) git-cliff.
Exit 0: all good. 1: something failed. 2: it could not run.
"""
import argparse
import concurrent.futures as cf
import json
import os
import re
import subprocess
import sys
import tempfile
import time

from published import BINARIES, GITHUB, binary_for, download, latest

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
# tests/docs_version_sync.rs fails when one of these is left behind.
PINNED = ["docs/index.html", "docs/install.sh", "docs/support/install.md", "docs/features/doctor.md"]
NPM = "@dpeluche/trs"
PLATFORMS = [f"{NPM}-cli-{p}" for p in ("darwin-arm64", "darwin-x64", "linux-arm64", "linux-x64", "win32-x64")]
SITE = "https://usetrs.dev"


def stop(why):
    print(f"release: {why}", file=sys.stderr)
    sys.exit(2)


def numbers(version):
    return tuple(map(int, version.split(".")))


def repin(text, old, new):
    """`text` with every `old` version as `new`, and how many there were."""
    return re.subn(rf"(?<![\d.]){re.escape(old)}(?!\.?\d)", new, text)


def read(path):
    with open(os.path.join(REPO, path), encoding="utf-8") as f:
        return f.read()


def write(path, text):
    with open(os.path.join(REPO, path), "w", encoding="utf-8") as f:
        f.write(text)


def current():
    return re.search(r'^version = "(.+)"', read("Cargo.toml"), re.M).group(1)


def output(*command, **options):
    """What a command prints, without the spaces around it. Raises when it fails."""
    p = subprocess.run(command, capture_output=True, text=True, cwd=options.pop("cwd", REPO), **options)
    if p.returncode:
        said = (p.stderr.strip() or p.stdout.strip() or "no message").splitlines()
        raise RuntimeError(f"{command[0]} exited {p.returncode}: {said[-1]}")
    return p.stdout.strip()


def step(*command, ok=(0,)):
    print(f"\n== {' '.join(command)}", flush=True)
    code = subprocess.run(command, cwd=REPO).returncode
    if code not in ok:
        stop(f"{command[0]} exited {code}")


def prepare(new):
    old = current()
    if not re.fullmatch(r"\d+\.\d+\.\d+", new):
        stop(f"not a version: {new}")
    if numbers(new) < numbers(old):
        stop(f"{new} is older than {old}, the version in Cargo.toml")
    if output("git", "branch", "--show-current") in ("main", ""):
        stop("make a branch for the release first")
    output("git", "fetch", "-q", "--tags", "origin", "main")
    if output("git", "tag", "-l", f"v{new}"):
        stop(f"v{new} is already tagged")
    if subprocess.run(["git", "merge-base", "--is-ancestor", "origin/main", "HEAD"], cwd=REPO).returncode:
        stop("this branch is behind origin/main: the changelog would miss what it lacks")

    if new != old:
        bumped = {path: repin(read(path), old, new) for path in PINNED}
        missing = [path for path, (_, times) in bumped.items() if not times]
        if missing:
            stop(f"{old} is not in {', '.join(missing)}: nothing was changed")
        write("Cargo.toml", read("Cargo.toml").replace(f'version = "{old}"', f'version = "{new}"', 1))
        for path, (text, times) in bumped.items():
            write(path, text)
            print(f"{path}: {times} x {old} -> {new}")
    step("scripts/cargo.sh", "build", "--release")  # Cargo.lock follows
    step("git-cliff", "-o", "CHANGELOG.md", "--tag", f"v{new}")
    step("scripts/sync-codebase-digest.sh")
    step(sys.executable, "scripts/diff-release.py", ok=(0, 1))
    step("git", "status", "--short")
    print(f"\nNow read the {new} section of CHANGELOG.md and explain every group above in the PR."
          "\nThe rest is in CONTRIBUTING.md, under Releasing.")
    return 0


def check_run(tag, _):
    runs = json.loads(output("gh", "run", "list", "-R", GITHUB, "--workflow", "release.yml", "--branch", tag, "--limit", "1", "--json", "status,conclusion,headSha"))
    if not runs:
        raise RuntimeError(f"no release run for {tag}: was the tag pushed?")
    state = runs[0]["conclusion"] or runs[0]["status"]
    if state != "success":
        raise RuntimeError(f"the release run is '{state}'")
    output("git", "fetch", "-q", "origin", "main")
    if subprocess.run(["git", "merge-base", "--is-ancestor", runs[0]["headSha"], "origin/main"], cwd=REPO).returncode:
        raise RuntimeError(f"{tag} is not a commit of main")
    return f"success, {runs[0]['headSha'][:7]} is in main"


def check_binaries(tag, tmp):
    if latest() != tag:
        raise RuntimeError(f"the latest release is {latest()}")
    download(tag, BINARIES, os.path.join(tmp, "binaries"))
    return f"{len(BINARIES)} match SHA256SUMS, and it is the latest"


def npm_view(*what):
    return json.loads(output("npm", "view", "--prefer-online", *what, "--json") or "null")


def check_npm(tag, _):
    version = tag[1:]
    tags = npm_view(NPM, "dist-tags")
    if tags["latest"] != version:
        raise RuntimeError(f"npm gives {tags['latest']}")
    wants = npm_view(f"{NPM}@{version}", "optionalDependencies")
    if wants != {name: version for name in PLATFORMS}:
        raise RuntimeError(f"{NPM} asks for {wants}")
    with cf.ThreadPoolExecutor() as pool:
        list(pool.map(lambda name: output("npm", "view", "--prefer-online", f"{name}@{version}", "dist.tarball"), PLATFORMS))
    return f"{len(PLATFORMS) + 1} packages"


def check_site(tag, _):
    if f"<span>{tag}</span>" not in output("curl", "-fsS", SITE):
        raise RuntimeError("the page shows another version")
    if output("curl", "-fsS", f"{SITE}/install.sh") != output("git", "show", f"{tag}:docs/install.sh"):
        raise RuntimeError(f"install.sh is not the one of {tag}")
    return "the page and install.sh"


def version_of(binary, tag, tmp):
    said = output(binary, "--version", env={**os.environ, "TRS_HOME": os.path.join(tmp, "trs-home")}).split("\n")[0]
    if said != f"trs {tag[1:]}":
        raise RuntimeError(f"it installed {said}")
    return said


def check_install_sh(tag, tmp):
    folder = os.path.join(tmp, "install-sh")
    env = {k: v for k, v in os.environ.items() if k != "TRS_VERSION"}
    output("sh", "-c", f"curl -fsSL {SITE}/install.sh | sh", env={**env, "TRS_INSTALL_DIR": folder})
    return version_of(os.path.join(folder, "trs"), tag, tmp)


def check_npm_install(tag, tmp):
    folder = os.path.join(tmp, "npm")
    output("npm", "install", "--prefer-online", "--no-audit", "--no-fund", "--prefix", folder, NPM)
    return version_of(os.path.join(folder, "node_modules", ".bin", "trs"), tag, tmp)


def check_linux_binary(tag, tmp):
    name = binary_for("Linux")
    path = download(tag, [name], os.path.join(tmp, "linux"))[0]
    return output("scripts/docker-smoke.sh", env={**os.environ, "TRS_BINARY": path}).splitlines()[-1]


def check_linux_npm(tag, _):
    said = output("docker", "run", "--rm", "node:24-alpine", "sh", "-c", f"npm install -g --no-fund {NPM} >/dev/null && trs --version")
    if said.split("\n")[0] != f"trs {tag[1:]}":
        raise RuntimeError(f"it installed {said}")
    return f"{said} on Alpine"


CHECKS = [
    ("release run", check_run),
    ("GitHub binaries", check_binaries),
    ("npm registry", check_npm),
    ("website", check_site),
    ("install.sh", check_install_sh),
    ("npm install", check_npm_install),
]
DOCKER = [("Linux binary", check_linux_binary), ("npm on Linux", check_linux_npm)]


def until(check, seconds, pause=10):
    """(passed, what it says), trying again until `seconds` have gone by."""
    end = time.time() + seconds
    while True:
        try:
            return True, check()
        except (RuntimeError, OSError, ValueError, KeyError, TypeError) as why:
            if time.time() + pause > end:
                return False, str(why)
        time.sleep(pause)


def verify(version, docker, wait):
    tag = f"v{version}"
    print(f"{tag} of {GITHUB}")
    with tempfile.TemporaryDirectory(prefix="trs-release-") as tmp, cf.ThreadPoolExecutor() as pool:
        running = [(name, pool.submit(until, lambda check=check: check(tag, tmp), wait)) for name, check in CHECKS + (DOCKER if docker else [])]
        failed = 0
        for name, result in running:
            passed, said = result.result()
            failed += not passed
            print(f"  {'ok  ' if passed else 'FAIL'}  {name}: {said}", flush=True)
    if not docker:
        print("  --    Linux containers: not run (--docker)")
    return 1 if failed else 0


def self_test():
    assert repin("v0.9.1 and 0.9.1.", "0.9.1", "0.10.0") == ("v0.10.0 and 0.10.0.", 2)
    assert repin("10.9.1 0.9.10 0.9.1.2 1.0.9.1", "0.9.1", "0.10.0")[1] == 0
    assert numbers("0.10.0") > numbers("0.9.9")
    for path in PINNED:
        assert repin(read(path), current(), "")[1], f"{path} does not name {current()}"
    tries = iter([RuntimeError("old"), RuntimeError("old"), "new"])

    def registry():
        answer = next(tries)
        if isinstance(answer, Exception):
            raise answer
        return answer

    assert until(registry, 5, pause=0) == (True, "new")
    tries = iter([RuntimeError("still old")])
    assert until(registry, 0) == (False, "still old")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--self-test", action="store_true")
    commands = ap.add_subparsers(dest="command")
    commands.add_parser("prepare").add_argument("version")
    after = commands.add_parser("verify")
    after.add_argument("version", nargs="?", help="default: the one in Cargo.toml")
    after.add_argument("--docker", action="store_true", help="also try the binary and the npm package on Linux")
    after.add_argument("--wait", type=int, default=180, metavar="SECONDS", help="how long to ask again (default 180)")
    options = ap.parse_args()
    try:
        if options.self_test:
            self_test()
            print("ok")
        elif options.command == "prepare":
            sys.exit(prepare(options.version))
        elif options.command == "verify":
            sys.exit(verify((options.version or current()).removeprefix("v"), options.docker, options.wait))
        else:
            ap.print_help()
            sys.exit(2)
    except (RuntimeError, FileNotFoundError) as why:
        stop(why)
