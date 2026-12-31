#!/usr/bin/env python3
"""How much of what an agent reads it had already read, line by line.

Reads Claude Code transcripts (read-only), prints ratios only.
Usage: scripts/reread-overlap.py [days] | --self-test
Method and results: docs/development/context-cost-research.md, section 2.
"""
import collections
import glob
import json
import os
import re
import sys
import tempfile
import time
from datetime import datetime, timezone
from multiprocessing import Pool

ROOT = os.path.expanduser("~/.claude/projects")
WORKERS = 4
RUN = 5  # lines in a row that must match, so a lone `}` or import is not a repeat
MARKS = ('"tool_use"', '"tool_result"', "compact_boundary")
LINE_NO = re.compile(r"^\s*\d+(?:\t|[:\-|]\s?|→|\s{2,})")
PROGRAM = re.compile(r"(?:^|[;&|(\n]|\bdo\b|\bthen\b)\s*(?:trs\s+(?:read\s+)?)?"
                     r"(cat|sed|head|tail|awk|nl|bat|git show|git diff|grep|rg|find|ls)\b")


def text_of(content):
    if isinstance(content, str):
        return content
    return "".join(p.get("text", "") for p in content or [] if isinstance(p, dict))


def kind(name, command):
    if name != "Bash":
        return f"{name} tool"
    used = set(PROGRAM.findall(command))
    if used & {"cat", "sed", "head", "tail", "awk", "nl", "bat"}:
        return "shell, reads files"
    if used & {"git show", "git diff"}:
        return "shell, git diff/show"
    return "shell, searches" if used else "shell, other"


def runs(text):
    """Lines with their size, and one key per run of RUN lines."""
    lines = []
    for raw in text.split("\n"):
        line = LINE_NO.sub("", raw, count=1).strip()
        if len(line) >= 2:
            lines.append((line, len(raw) + 1))
    keys = [hash(tuple(x[0] for x in lines[i:i + RUN])) for i in range(len(lines) - RUN + 1)]
    return lines, keys


def results(path):
    """(id, time, kind, size, still in context, lost to a compaction) per call."""
    out, done, tools, shown, era = [], set(), {}, {}, 0
    for line in open(path, errors="ignore"):
        if not any(m in line for m in MARKS):
            continue
        try:
            e = json.loads(line)
        except ValueError:
            continue
        t = e.get("timestamp", "")
        if e.get("subtype") == "compact_boundary":
            if t not in done:
                done.add(t)
                era += 1
            continue
        m = e.get("message")
        blocks = m.get("content") if isinstance(m, dict) else None
        for b in blocks if isinstance(blocks, list) else []:
            if not isinstance(b, dict):
                continue
            if b.get("type") == "tool_use":
                tools[b["id"]] = (b.get("name", "?"), b.get("input") or {})
            elif b.get("type") == "tool_result" and b.get("tool_use_id") in tools:
                cid = b["tool_use_id"]
                name, inp = tools[cid]
                # A resumed session writes its history again, with the same ids.
                if cid in done or name not in ("Bash", "Read", "Grep"):
                    continue
                done.add(cid)
                lines, keys = runs(text_of(b.get("content", "")))
                seen = [-1] * len(lines)
                for i, k in enumerate(keys):
                    for j in range(i, i + RUN) if k in shown else ():
                        seen[j] = max(seen[j], shown[k])
                shown.update((k, era) for k in keys)
                now = sum(size for (_, size), s in zip(lines, seen) if s == era)
                lost = sum(size for (_, size), s in zip(lines, seen) if 0 <= s < era)
                total = sum(size for _, size in lines)
                out.append((cid, t, kind(name, inp.get("command", "")), total, now, lost))
    return out


def main(days):
    cut = time.time() - days * 86400
    cut_iso = datetime.fromtimestamp(cut, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S")
    paths = glob.glob(f"{ROOT}/*/*.jsonl") + glob.glob(f"{ROOT}/*/*/subagents/**/*.jsonl", recursive=True)
    paths = sorted((p for p in paths if os.path.getmtime(p) >= cut), key=os.path.getsize, reverse=True)
    rows, counted = collections.defaultdict(lambda: [0, 0, 0]), set()
    with Pool(WORKERS) as pool:
        for calls in pool.imap_unordered(results, paths):
            for cid, t, k, *sizes in calls:
                if cid in counted or t < cut_iso:
                    continue
                counted.add(cid)
                for key in (k, "all"):
                    rows[key] = [a + b for a, b in zip(rows[key], sizes)]
    whole = max(rows["all"][0], 1)
    print(f"== last {days} days, {len(counted)} calls ==")
    print(f"{'':22} {'of the text':>12} {'in context':>11} {'compacted':>10}")
    for k, (total, now, lost) in sorted(rows.items(), key=lambda x: -x[1][0]):
        d = max(total, 1)
        print(f"{k:22} {100 * total / whole:11.1f}% {100 * now / d:10.1f}% {100 * lost / d:9.1f}%")


def self_test():
    src = [f"let value_{i} = compute({i});" for i in range(200)]

    def call(cid, name, inp, lines):
        use = {"type": "tool_use", "id": cid, "name": name, "input": inp}
        res = {"type": "tool_result", "tool_use_id": cid, "content": "\n".join(lines)}
        return [{"timestamp": "t", "message": {"content": [b]}} for b in (use, res)]

    first = call("a", "Bash", {"command": "sed -n 1,100p f"}, src[:100])
    log = first + call("b", "Bash", {"command": "sed -n 51,150p f"}, src[50:150]) + first
    log += call("c", "Read", {}, [f"{i + 1}\t{x}" for i, x in enumerate(src)])
    log += [{"timestamp": "c1", "subtype": "compact_boundary"}]
    log += call("d", "Bash", {"command": "cat f"}, src)
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as f:
        f.write("\n".join(map(json.dumps, log)))
        f.flush()
        got = [(cid, round(now / total, 2), round(lost / total, 2)) for cid, _, _, total, now, lost in results(f.name)]
    # By size, not by lines: 101-150 have one digit more.
    want = [("a", 0, 0), ("b", 0.48, 0), ("c", 0.74, 0), ("d", 0, 1)]
    assert got == want, got
    print("ok")


if __name__ == "__main__":
    arg = sys.argv[1] if len(sys.argv) > 1 else "30"
    if arg == "--self-test":
        self_test()
    elif arg.isdigit():
        main(int(arg))
    else:
        sys.exit(__doc__.strip())
