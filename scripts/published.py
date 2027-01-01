"""What the release scripts share: the published binaries of a version, each one
checked against its SHA256SUMS."""
import hashlib
import os
import platform
import subprocess

GITHUB = "dPeluChe/trs"
BINARIES = ["trs-darwin-arm64", "trs-darwin-x64", "trs-linux-arm64", "trs-linux-x64", "trs-windows-x64.exe"]


def binary_for(system):
    """The name of the published binary for `system` on this machine's processor."""
    arch = "arm64" if platform.machine().lower() in ("arm64", "aarch64") else "x64"
    return f"trs-{system.lower()}-{arch}" + (".exe" if system == "Windows" else "")


def download(tag, names, folder):
    """The paths of `names` in `folder`. What is already there is only checked again."""
    paths = [os.path.join(folder, name) for name in names]
    if not all(map(os.path.exists, [*paths, os.path.join(folder, "SHA256SUMS")])):
        patterns = [arg for name in [*names, "SHA256SUMS"] for arg in ("-p", name)]
        got = subprocess.run(["gh", "release", "download", tag, "-R", GITHUB, "-D", folder, "--clobber", *patterns], capture_output=True, text=True)
        if got.returncode:
            raise RuntimeError(f"could not download {tag}: {got.stderr.strip()}")
    with open(os.path.join(folder, "SHA256SUMS")) as f:
        sums = f.read().splitlines()
    for name, path in zip(names, paths):
        with open(path, "rb") as f:
            if f"{hashlib.sha256(f.read()).hexdigest()}  {name}" not in sums:
                raise RuntimeError(f"{path} does not match its SHA256SUMS")
        os.chmod(path, 0o755)
    return paths


def latest():
    got = subprocess.run(["gh", "release", "view", "-R", GITHUB, "--json", "tagName", "-q", ".tagName"], capture_output=True, text=True)
    if got.returncode or not got.stdout.strip():
        raise RuntimeError(f"gh did not give the latest release: {got.stderr.strip()}")
    return got.stdout.strip()
