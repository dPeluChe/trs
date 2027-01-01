"""What the release scripts share: running a command, and the published binaries of
a version, each one checked against its SHA256SUMS."""
import hashlib
import os
import platform
import subprocess

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
GITHUB = "dPeluChe/trs"


def output(*command, env=None):
    """What a command prints, without the spaces around it. Raises when it fails."""
    p = subprocess.run(command, capture_output=True, text=True, cwd=REPO, env=env)
    if p.returncode:
        said = (p.stderr.strip() or p.stdout.strip() or "no message").splitlines()
        raise RuntimeError(f"{command[0]} exited {p.returncode}: {said[-1]}")
    return p.stdout.strip()


def latest():
    return output("gh", "release", "view", "-R", GITHUB, "--json", "tagName", "-q", ".tagName")


def binary_for(system):
    """The name of the published binary for `system` on this machine's processor."""
    arch = "arm64" if platform.machine().lower() in ("arm64", "aarch64") else "x64"
    return f"trs-{system.lower()}-{arch}" + (".exe" if system == "Windows" else "")


def download(tag, names, folder):
    """The paths of `names` in `folder`. What is already there is only checked again."""
    paths = [os.path.join(folder, name) for name in names]
    if not all(map(os.path.exists, [*paths, os.path.join(folder, "SHA256SUMS")])):
        patterns = [arg for name in [*names, "SHA256SUMS"] for arg in ("-p", name)]
        output("gh", "release", "download", tag, "-R", GITHUB, "-D", folder, "--clobber", *patterns)
    with open(os.path.join(folder, "SHA256SUMS")) as f:
        sums = f.read().splitlines()
    for name, path in zip(names, paths):
        with open(path, "rb") as f:
            if f"{hashlib.sha256(f.read()).hexdigest()}  {name}" not in sums:
                raise RuntimeError(f"{path} does not match its SHA256SUMS")
        os.chmod(path, 0o755)
    return paths
