#!/usr/bin/env python3
"""The mechanical parts of a release, before the PR and after the tag.

    scripts/release.py prepare X.Y.Z      on a branch: version, docs, changelog, digest, comparison
    scripts/release.py verify [X.Y.Z]     after the tag: what people can install now
    scripts/release.py verify --docker    the same, and on Linux in containers

prepare changes files and commits nothing. It can run again on the same version,
for example after a fix. Most of its time is the release build. The places in the
docs that name the version are in scripts/pinned-versions.json.

verify reads GitHub, npm and usetrs.dev and installs trs in a temporary folder, in
a few seconds. What still shows an older version is asked again for --wait seconds.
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
from unittest.mock import Mock

from published import GITHUB, REPO, binary_for, download, latest, output

NPM = "@dpeluche/trs"
SITE = "https://usetrs.dev"


class NotYet(RuntimeError):
    """A registry or a page that may still be catching up: worth asking again."""


def stop(why):
    print(f"release: {why}", file=sys.stderr)
    sys.exit(2)


def read(path):
    with open(os.path.join(REPO, path), encoding="utf-8") as f:
        return f.read()


def write(path, text):
    with open(os.path.join(REPO, path), "w", encoding="utf-8") as f:
        f.write(text)


def current():
    return re.search(r'^version = "(.+)"', read("Cargo.toml"), re.M).group(1)


def numbers(version):
    return tuple(map(int, version.split(".")))


def contains(branch, commit):
    return not subprocess.run(["git", "merge-base", "--is-ancestor", commit, branch], cwd=REPO).returncode


def step(*command, ok=(0,)):
    print(f"\n== {' '.join(command)}", flush=True)
    code = subprocess.run(command, cwd=REPO).returncode
    if code not in ok:
        stop(f"{command[0]} exited {code}")


def repin(old, new):
    """Each file that names the version, with `new` in its pinned places only."""
    files = {"Cargo.toml": read("Cargo.toml").replace(f'\nversion = "{old}"', f'\nversion = "{new}"', 1)}
    for path, pin in json.loads(read("scripts/pinned-versions.json")):
        text = files.get(path) or read(path)
        was = pin.replace("{}", old)
        if was not in text:
            stop(f"{path} does not say {was.strip()!r}: nothing was changed")
        files[path] = text.replace(was, pin.replace("{}", new))
    return files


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
    if not contains("HEAD", "origin/main"):
        stop("this branch is behind origin/main: the changelog would miss what it lacks")

    for path, text in repin(old, new).items():
        write(path, text)
    step("git-cliff", "-o", "CHANGELOG.md", "--tag", f"v{new}")
    # One command, so no other worktree builds between the build and the comparison.
    # The build also brings Cargo.lock to the new version.
    build = 'cargo build --release && scripts/sync-codebase-digest.sh || exit 2; exec "$0" scripts/diff-release.py'
    step("scripts/with-target.sh", "sh", "-c", build, sys.executable, ok=(0, 1))
    step("git", "status", "--short")
    print(f"\nNow read the {new} section of CHANGELOG.md and explain every group above in the PR."
          "\nThe rest is in CONTRIBUTING.md, under Releasing.")
    return 0


def check_run(tag):
    runs = json.loads(output("gh", "run", "list", "-R", GITHUB, "--workflow", "release.yml", "--branch", tag, "--limit", "1", "--json", "status,conclusion,headSha"))
    if not runs:
        raise RuntimeError(f"no release run for {tag}: was the tag pushed?")
    state, sha = runs[0]["conclusion"] or runs[0]["status"], runs[0]["headSha"]
    if state != "success":
        raise RuntimeError(f"the release run is '{state}'")
    output("git", "fetch", "-q", "--tags", "origin", "main")
    if not contains("origin/main", sha):
        raise RuntimeError(f"{tag} is not a commit of main")
    return f"success, {sha[:7]} is in main"


def platform_packages():
    return list(json.loads(read("npm/package.json"))["optionalDependencies"])


def check_binaries(tag, tmp):
    if latest() != tag:
        raise NotYet(f"the latest release is {latest()}")
    assets = output("gh", "release", "view", tag, "-R", GITHUB, "--json", "assets", "-q", ".assets[].name").split()
    binaries = [name for name in assets if name != "SHA256SUMS"]
    if len(binaries) != len(platform_packages()):
        raise RuntimeError(f"{len(binaries)} binaries for {len(platform_packages())} npm platforms")
    for path in download(tag, binaries, os.path.join(tmp, "binaries")):
        try:
            output("gh", "attestation", "verify", path, "-R", GITHUB)
        except RuntimeError as why:
            raise NotYet(f"no attestation for {os.path.basename(path)}: {why}") from why
    return f"{len(binaries)} match SHA256SUMS and are attested, and it is the latest"


def check_npm(tag, _):
    def view(*what):
        try:
            return json.loads(output("npm", "view", "--prefer-online", *what, "--json"))
        except RuntimeError as why:
            raise NotYet(f"{what[0]}: {why}") from why

    version, names = tag[1:], platform_packages()
    main = view(f"{NPM}@latest", "version", "optionalDependencies")
    if main["version"] != version:
        raise NotYet(f"npm gives {main['version']}")
    if main["optionalDependencies"] != dict.fromkeys(names, version):
        raise RuntimeError(f"{NPM} asks for {main['optionalDependencies']}")
    with cf.ThreadPoolExecutor() as pool:
        list(pool.map(lambda name: view(f"{name}@{version}", "version"), names))
    return f"{len(names) + 1} packages"


def check_site(tag, _):
    if f"<span>{tag}</span>" not in output("curl", "-fsS", SITE):
        raise NotYet("the page shows another version")
    if output("curl", "-fsS", f"{SITE}/install.sh") != output("git", "show", f"{tag}:docs/install.sh"):
        raise NotYet(f"install.sh is not the one of {tag}")
    return "the page and install.sh"


def installed(said, tag):
    first = said.split("\n")[0]
    if first != f"trs {tag[1:]}":
        raise NotYet(f"it installed {first}")
    return first


def check_install_sh(tag, tmp):
    folder = os.path.join(tmp, "install-sh")
    output("sh", "-c", f"curl -fsSL {SITE}/install.sh | sh", env={**os.environ, "TRS_VERSION": "", "TRS_INSTALL_DIR": folder})
    return installed(output(os.path.join(folder, "trs"), "--version"), tag)


def check_npm_install(tag, tmp):
    folder = os.path.join(tmp, "npm")
    output("npm", "install", "--prefer-online", "--no-audit", "--no-fund", "--prefix", folder, NPM)
    try:
        said = output(os.path.join(folder, "node_modules", ".bin", "trs"), "--version")
    except RuntimeError as why:
        # npm installs without a word when the package with the binary is late.
        raise NotYet(f"it installed no binary: {why}") from why
    return installed(said, tag)


def check_linux_binary(tag, tmp):
    path = download(tag, [binary_for("Linux")], os.path.join(tmp, "linux"))[0]
    return output("scripts/docker-smoke.sh", env={**os.environ, "TRS_BINARY": path}).splitlines()[-1]


def check_linux_npm(tag, _):
    install = f"npm install -g --no-fund {NPM} >/dev/null && trs --version"
    return installed(output("docker", "run", "--rm", "node:24-alpine", "sh", "-c", install), tag) + " on Alpine"


CHECKS = [
    ("GitHub binaries", check_binaries),
    ("npm registry", check_npm),
    ("website", check_site),
    ("install.sh", check_install_sh),
    ("npm install", check_npm_install),
]
DOCKER = [("Linux binary", check_linux_binary), ("npm on Linux", check_linux_npm)]


def until(check, seconds, pause=10):
    """(passed, what it says). Only a NotYet is tried again, until `seconds` have gone by."""
    end = time.time() + seconds
    while True:
        try:
            return True, check()
        except NotYet as why:
            if time.time() + pause > end:
                return False, str(why)
        except (RuntimeError, OSError, ValueError, KeyError) as why:
            return False, str(why)
        time.sleep(pause)


def verify(version, docker, wait):
    tag = f"v{version}"
    print(f"{tag} of {GITHUB}")
    checks = CHECKS + (DOCKER if docker else [])
    passed, said = until(lambda: check_run(tag), 0)
    print(f"  {'ok  ' if passed else 'FAIL'}  release run: {said}", flush=True)
    if not passed:
        print("  --    the rest: not checked")
        return 1
    failed = 0
    with tempfile.TemporaryDirectory(prefix="trs-release-") as tmp, cf.ThreadPoolExecutor() as pool:
        results = pool.map(lambda named: until(lambda: named[1](tag, tmp), wait), checks)
        for (name, _), (passed, said) in zip(checks, results):
            failed += not passed
            print(f"  {'ok  ' if passed else 'FAIL'}  {name}: {said}", flush=True)
    if not docker:
        print("  --    Linux containers: not run (--docker)")
    return 1 if failed else 0


def self_test():
    assert numbers("0.10.0") > numbers("0.9.9")
    now = current()
    files = repin(now, "99.0.1")
    assert 'name = "trs-cli"\nversion = "99.0.1"\n' in files["Cargo.toml"]
    assert "<span>v99.0.1</span>" in files["docs/index.html"]
    slow = Mock(side_effect=[NotYet("old"), NotYet("old"), "new"])
    assert until(slow, 5, pause=0) == (True, "new")
    assert until(Mock(side_effect=NotYet("still old")), 0) == (False, "still old")
    broken = Mock(side_effect=RuntimeError("bad sum"))
    assert until(broken, 60) == (False, "bad sum") and broken.call_count == 1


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
