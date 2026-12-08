#!/usr/bin/env python3
"""Context-cost numbers for docs/development/context-cost-research.md.

Reads Claude Code transcripts (read-only). Usage: scripts/context-cost.py [days]
"""
import collections
import glob
import hashlib
import json
import os
import re
import sys
import time
from datetime import datetime

DAYS = int(sys.argv[1]) if len(sys.argv) > 1 else 30
CUT = time.time() - DAYS * 86400
ROOT = os.path.expanduser("~/.claude/projects")


def files():
    main = glob.glob(f"{ROOT}/*/*.jsonl")
    sub = glob.glob(f"{ROOT}/*/*/subagents/*.jsonl")
    return [f for f in main + sub if os.path.getmtime(f) >= CUT]


def entries(path):
    for line in open(path, errors="ignore"):
        try:
            yield json.loads(line)
        except ValueError:
            continue


def ts(s):
    try:
        return datetime.fromisoformat(s.replace("Z", "+00:00")).timestamp()
    except (AttributeError, ValueError):
        return None


def text_of(content):
    if isinstance(content, str):
        return content
    return "".join(p.get("text", "") for p in content if isinstance(p, dict))


def cmd_key(inp):
    if "command" not in inp:
        return "Read/Grep tool"
    c = re.sub(r"^\s*(cd [^&;]+(&&|;)\s*)+", "", inp["command"].strip())
    w = c.split() or ["?"]
    if w[0] == "trs" and len(w) > 1:
        w = w[1:]
    if w[0] in ("git", "gh", "cargo", "sed", "docker") and len(w) > 1:
        return f"{w[0]} {w[1]}"[:28]
    return w[0][:20]


usage = collections.Counter()
causes = collections.defaultdict(lambda: [0, 0])
tool_chars = collections.Counter()
images = 0
rep_total = rep_dup = 0
rep_by_cmd = collections.Counter()
seen_ids = set()

for path in files():
    is_sub = "/subagents/" in path
    prev_t = prev_model = None
    first = True
    compacted = False
    tools, hashes = {}, set()
    for e in entries(path):
        if e.get("isCompactSummary") or e.get("subtype") == "compact_boundary":
            compacted = True
            hashes = set()
        m = e.get("message")
        if not isinstance(m, dict):
            continue
        u, mid = m.get("usage"), m.get("id")
        if u and mid and mid not in seen_ids:
            seen_ids.add(mid)
            usage["requests"] += 1
            usage["input"] += u.get("input_tokens", 0)
            usage["output"] += u.get("output_tokens", 0)
            r = u.get("cache_read_input_tokens", 0)
            w = u.get("cache_creation_input_tokens", 0)
            usage["read"] += r
            usage["write"] += w
            if w > 20000 and w > r:
                t = ts(e.get("timestamp", ""))
                gap = t - prev_t if t and prev_t else 0
                if compacted:
                    c = "compaction"
                elif first:
                    c = "subagent start" if is_sub else "new session"
                elif prev_model and m.get("model") != prev_model:
                    c = "model switch"
                elif gap > 3600:
                    c = "idle >1h (resume)"
                elif gap > 300:
                    c = "idle 5-60m"
                else:
                    c = "other"
                causes[c][0] += 1
                causes[c][1] += w
            compacted = False
            first = False
            prev_t = ts(e.get("timestamp", "")) or prev_t
            prev_model = m.get("model")
        content = m.get("content")
        if not isinstance(content, list):
            continue
        for b in content:
            if b.get("type") == "tool_use":
                name = b.get("name", "?")
                if name.startswith("mcp__"):
                    name = "mcp:" + name.split("__")[1]
                tools[b["id"]] = (name, b.get("input") or {})
            elif b.get("type") == "tool_result" and b.get("tool_use_id") in tools:
                name, inp = tools[b["tool_use_id"]]
                raw = b.get("content", "")
                if isinstance(raw, list):
                    images += sum(1 for p in raw if isinstance(p, dict) and p.get("type") == "image")
                s = text_of(raw)
                tool_chars[name] += len(s)
                if name in ("Bash", "Read", "Grep") and len(s) >= 300:
                    rep_total += len(s)
                    h = hashlib.sha1(s.encode()).hexdigest()
                    if h in hashes:
                        rep_dup += len(s)
                        rep_by_cmd[cmd_key(inp)] += len(s)
                    hashes.add(h)

M = 1e6
print(f"== last {DAYS} days, {usage['requests']} requests ==")
inp = usage["input"] + usage["read"] + usage["write"]
for k in ("read", "write", "input"):
    print(f"{k:6} {usage[k] / M:9.0f}M  {100 * usage[k] / inp:5.1f}% of input")
print(f"output {usage['output'] / M:9.0f}M")
if usage["write"]:
    print(f"reads per written token: {usage['read'] / usage['write']:.0f}")
print("\n== cache rebuilds by cause ==")
tot = sum(v[1] for v in causes.values()) or 1
for c, (n, w) in sorted(causes.items(), key=lambda x: -x[1][1]):
    print(f"{c:20} {n:6} {w / M:7.0f}M {100 * w / tot:4.0f}%")
print("\n== tool output text by source ==")
tot = sum(tool_chars.values()) or 1
for k, v in tool_chars.most_common(10):
    print(f"{k:22} {v / M:7.1f}M chars {100 * v / tot:5.1f}%")
print(f"images in tool results: {images}")
print("\n== byte-identical repeats (Bash/Read/Grep, >=300 chars) ==")
print(f"{rep_dup / M:.1f}M of {rep_total / M:.0f}M chars ({100 * rep_dup / max(rep_total, 1):.1f}%)")
for k, v in rep_by_cmd.most_common(8):
    print(f"  {k:28} {v / M:5.1f}M")
