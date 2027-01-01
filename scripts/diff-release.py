#!/usr/bin/env python3
"""What this build prints differently from a published release, on the same input.

    scripts/diff-release.py                     this build against the latest release
    scripts/diff-release.py --only ls,clean     some commands (while working on one)
    scripts/diff-release.py --old v0.14.1       another release, or the path of a binary

Every file of tests/fixture_data goes through every parser and converter of both
binaries, as text and as --json; then commands from your own Claude Code sessions
go through both hooks. Differences are grouped by what changed. Before a release,
explain every group: a change made on purpose, or a regression.

Needs a build: cargo build --release. What a release printed is kept in
~/.cache/trs-bench, so the second run against it takes half the time.
Exit 0: nothing differs. 1: something does. 2: it could not run.
"""
import argparse
import collections
import concurrent.futures as cf
import glob
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
import time

from transcripts import read_events, recent

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
CACHE = os.environ.get("TRS_BENCH_DIR", os.path.expanduser("~/.cache/trs-bench"))
GITHUB = "dPeluChe/trs"
RUNNERS = ["pytest", "jest", "vitest", "npm", "pnpm", "bun"]
OTHER_FORMATS = ["--agent", "--csv", "--tsv", "--raw"]
FORMATTED = ["git-status", "git-diff", "ls", "grep", "logs"]
CONVERTERS = {"clean": False, "trim": False, "txt2md": False, "html2md": True, "read": True, "tail": True}


def stop(why):
    print(f"diff-release: {why}", file=sys.stderr)
    sys.exit(2)


def digest(data):
    return hashlib.sha256(data).hexdigest()[:24]


class Trs:
    def __init__(self, path, home):
        self.path, self.home = path, home
        os.makedirs(home)
        with open(path, "rb") as f:
            self.seen_file = os.path.join(CACHE, "diff-release", hashlib.sha256(f.read()).hexdigest()[:16] + ".json")
        self.seen = {}
        if os.path.exists(self.seen_file):
            with open(self.seen_file) as f:
                self.seen = json.load(f)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("TRS_")}
        self.env["TRS_HOME"] = home

    def run(self, args, data):
        p = subprocess.run([self.path, *args], input=data, capture_output=True, env=self.env, cwd=REPO, close_fds=False)
        home = self.home.encode()
        return p.returncode, p.stdout.replace(home, b"$TRS_HOME"), p.stderr.replace(home, b"$TRS_HOME")

    def same_as(self, args, data, answer):
        """Whether this binary gives `answer`; one it gave before is not asked again."""
        key = digest(repr(args).encode() + data)
        if key not in self.seen:
            self.seen[key] = digest(repr(self.run(args, data)).encode())
        return self.seen[key] == digest(repr(answer).encode())

    def save(self):
        os.makedirs(os.path.dirname(self.seen_file), exist_ok=True)
        with open(self.seen_file, "w") as f:
            json.dump(self.seen, f)

    def parsers(self):
        listed = self.run(["parse", "--help"], b"")[1].decode().split("Commands:")[-1].split("Options:")[0]
        return re.findall(r"^  ([a-z][a-z0-9-]+) ", listed, re.M)


def release(tag):
    """The published binary of `tag` for this machine, checked against its SHA256SUMS."""
    system = {"Darwin": "darwin", "Linux": "linux", "Windows": "windows"}.get(platform.system())
    arch = "arm64" if platform.machine().lower() in ("arm64", "aarch64") else "x64"
    name = f"trs-{system}-{arch}" + (".exe" if system == "windows" else "")
    folder = os.path.join(CACHE, "releases", tag)
    path = os.path.join(folder, name)
    get = ["gh", "release", "download", tag, "-R", GITHUB, "-D", folder, "--clobber", "-p", name, "-p", "SHA256SUMS"]
    if not os.path.exists(path) and subprocess.run(get).returncode:
        stop(f"could not download {name} of {tag}")
    with open(path, "rb") as f, open(os.path.join(folder, "SHA256SUMS")) as sums:
        if f"{hashlib.sha256(f.read()).hexdigest()}  {name}" not in sums.read().splitlines():
            stop(f"{path} does not match its SHA256SUMS")
    os.chmod(path, 0o755)
    return path


def latest():
    p = subprocess.run(["gh", "release", "view", "-R", GITHUB, "--json", "tagName", "-q", ".tagName"], capture_output=True, text=True)
    return p.stdout.strip() or stop("gh did not give the latest release: pass --old")


def cases(parsers, only):
    def wanted(command):
        return not only or command in only

    for path in sorted(glob.glob(os.path.join(REPO, "tests/fixture_data/*"))):
        if not os.path.isfile(path):
            continue
        with open(path, "rb") as f:
            data = f.read()
        rel = os.path.relpath(path, REPO)
        for parser in filter(wanted, parsers):
            for extra in [["--runner", r] for r in RUNNERS] if parser == "test" else [[]]:
                for flags in [], ["--json"]:
                    yield rel, [*flags, "parse", parser, *extra], data
            for flag in OTHER_FORMATS if parser in FORMATTED else []:
                yield rel, [flag, "parse", parser], data
        for command, takes_file in CONVERTERS.items():
            for flags in ([], ["--json"]) if wanted(command) else ():
                yield rel, [*flags, command, *([rel] if takes_file else [])], data


def kind(value):
    if value is None or isinstance(value, bool):
        return json.dumps(value)
    return type(value).__name__


def json_changes(a, b, at=""):
    if isinstance(a, dict) and isinstance(b, dict):
        for key in a.keys() | b.keys():
            here = f"{at}.{key}"
            if key not in b or key not in a:
                yield f"{here} {'gone' if key in a else 'new'}"
            else:
                yield from json_changes(a[key], b[key], here)
    elif isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        for x, y in zip(a, b):
            yield from json_changes(x, y, f"{at}[]")
    elif a != b or type(a) is not type(b):
        yield f"{at or '.'} {kind(a)} -> {kind(b)}"


def clip(text):
    return repr(re.sub(r"\d+", "#", text)[:70])


def text_change(a, b):
    """The first line that differs, without what both versions of it share."""
    a, b = (x.decode(errors="replace").splitlines() for x in (a, b))
    i = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
    if a == b:
        return "same lines, other line endings"
    if i >= min(len(a), len(b)):
        was, now = (x[i] if i < len(x) else "" for x in (a, b))
        return f"{'line gone' if was or len(a) > len(b) else 'new line'} {clip(was or now)}"
    was, now = a[i], b[i]
    start = len(os.path.commonprefix([was, now]))
    end = len(os.path.commonprefix([was[start:][::-1], now[start:][::-1]]))
    return f"{clip(was[start:len(was) - end])} -> {clip(now[start:len(now) - end])}"


def changes(old, new):
    """Why two (code, stdout, stderr) differ, one line per reason."""
    found = set()
    if old[0] != new[0]:
        found.add(f"exit {old[0]} -> {new[0]}")
    if old[1] != new[1]:
        try:
            found |= set(json_changes(json.loads(old[1]), json.loads(new[1]))) or {"same JSON, other order or spacing"}
        except ValueError:
            found.add("text " + text_change(old[1], new[1]))
    if old[2] != new[2]:
        found.add("stderr " + text_change(old[2], new[2]))
    return found


def compare(old, new, case):
    name, args, data = case
    b = new.run(args, data)
    if old.same_as(args, data, b):
        return None
    a = old.run(args, data)
    found = changes(a, b)
    for label, trs, first in (("old", old, a), ("new", new, b)):
        if any(trs.run(args, data) != first for _ in range(2)):
            found.add(f"NOT STABLE: {label} prints something else on every run")
    return " ".join(x for x in args if x != name), os.path.basename(name), found


def bare(command):
    """Sessions hold the command after the hook: take what the hook added out."""
    return re.sub(r"(?:TRS_(?:AGENT|CTX)=\S+ )+trs ", "", command)


def session_commands(wanted):
    seen = {}
    for path in recent(30)[0]:
        for event in read_events(path, ['"Bash"']):
            content = (event.get("message") or {}).get("content")
            for call in content if isinstance(content, list) else []:
                if isinstance(call, dict) and call.get("name") == "Bash":
                    seen[bare((call.get("input") or {}).get("command") or "")] = None
            if len(seen) >= wanted:
                return list(seen)[:wanted]
    return list(seen)


def hook_change(old, new, command):
    """(rewritten or not, what changed, the simple commands it is made of)"""
    answers = [t.run(["rewrite", "--json", "--caller", "claude"], command.encode())[:2] for t in (old, new)]
    try:
        was, now = (json.loads(out) for _, out in answers)
    except ValueError:
        return False, None if answers[0] == answers[1] else "no answer", []
    why = None
    if answers[0] != answers[1]:
        moved = bool(was["rewrite"]), bool(now["rewrite"])
        why = {(True, False): "no longer rewritten", (False, True): "now rewritten"}.get(moved, "another answer")
    return bool(was["rewrite"]), why, was["segments"]


def report(groups, unit):
    for why, rows in sorted(groups.items(), key=lambda g: -len(g[1])):
        commands, inputs = (sorted({r[i] for r in rows}) for i in (0, 1))
        print(f"\n{len(rows)} {unit}: {why}")
        for label, names in ("in", commands), ("on", inputs):
            print(f"  {label} {', '.join(names[:5])}{f' and {len(names) - 5} more' if len(names) > 5 else ''}")


def main(args):
    started = time.time()
    new_path = os.path.abspath(args.new)
    old_path = os.path.abspath(args.old) if args.old and os.path.isfile(args.old) else release(args.old or latest())
    if not os.path.isfile(new_path):
        stop(f"no build at {args.new}: run cargo build --release")
    only = set(filter(None, args.only.split(",")))
    with tempfile.TemporaryDirectory(prefix="trs-diff-") as tmp, cf.ThreadPoolExecutor(args.jobs) as pool:
        old, new = Trs(old_path, os.path.join(tmp, "old")), Trs(new_path, os.path.join(tmp, "new"))
        names = [t.run(["--version"], b"")[1].decode().split("\n")[0] for t in (old, new)]
        print(f"old: {names[0]} ({old_path})\nnew: {names[1]} ({new_path})")
        known = set(old.parsers())
        parsers = new.parsers()
        unknown = only - set(parsers) - set(CONVERTERS)
        if unknown or not parsers:
            stop(f"not a parser or converter of this build: {', '.join(sorted(unknown)) or 'none found'}")
        added = [p for p in parsers if p not in known]
        if added or known - set(parsers):
            print(f"parsers new: {', '.join(added) or 'none'}. Gone: {', '.join(sorted(known - set(parsers))) or 'none'}")

        todo = list(cases([p for p in parsers if p in known], only))
        differ = [d for d in pool.map(lambda c: compare(old, new, c), todo) if d]
        old.save()
        groups = collections.defaultdict(list)
        for command, name, found in differ:
            for why in found:
                groups[why].append((command, name))
        print(f"\nstored outputs: {len(todo)} cases, {len(differ)} differ")
        report(groups, "cases")

        def ask(commands):
            return list(pool.map(lambda c: hook_change(old, new, c), commands))

        # A chain is often left alone whole: its parts alone test the rewriter.
        commands = [] if only else session_commands(args.hook)
        answers = ask(commands)
        whole = set(commands)
        parts = [p for p in dict.fromkeys(p for a in answers for p in a[2]) if p not in whole][: args.hook]
        commands, answers = commands + parts, answers + ask(parts)
        moved = collections.defaultdict(list)
        for command, (_, why, _) in zip(commands, answers):
            if why:
                moved[why].append((command if args.show else os.path.basename((command.split() or ["?"])[0])[:30], "the hook"))
        if commands:
            total = sum(len(rows) for rows in moved.values())
            print(f"\nhook: {len(commands)} commands from your sessions, {sum(a[0] for a in answers)} rewritten, {total} differ")
            report(moved, "commands")
        elif not only:
            print("\nhook: not compared, no Claude Code sessions on this machine")
    print(f"\n{time.time() - started:.0f} s")
    return 1 if differ or moved else 0


def self_test():
    same = (0, b'{"a": 1, "b": 2}', b"")
    assert changes(same, (0, b'{"b": 2, "a": 1}', b"")) == {"same JSON, other order or spacing"}
    assert changes((0, b'{"l": [{"x": false}]}', b""), (0, b'{"l": [{"x": null}]}', b"")) == {".l[].x false -> null"}
    assert changes((0, b'{"n": 1}', b""), (0, b'{"n": true}', b"")) == {".n int -> true"}
    assert changes((0, b"a\n(41% less)\n", b""), (1, b"a\n", b"bad\n")) == {
        "exit 0 -> 1", "text line gone '(#% less)'", "stderr new line 'bad'"}
    assert changes((0, b"ok (41% less)\n", b""), (0, b"ok\n", b"")) == {"text ' (#% less)' -> ''"}
    assert bare("cd x && TRS_AGENT=claude TRS_CTX=1 trs git status") == "cd x && git status"


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--old", help="a release tag or a binary (default: the latest release)")
    ap.add_argument("--new", default=os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(REPO, "target")), "release", "trs.exe" if os.name == "nt" else "trs"))
    ap.add_argument("--only", default="", help="parsers or converters, by comma; leaves the hook out")
    ap.add_argument("--hook", type=int, default=2000, metavar="N", help="commands from your sessions, and as many of their parts (default 2000)")
    ap.add_argument("--show", action="store_true", help="print the commands the hook answers differently: they may hold secrets")
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--self-test", action="store_true")
    options = ap.parse_args()
    if options.self_test:
        self_test()
        print("ok")
    else:
        sys.exit(main(options))
