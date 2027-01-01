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
from datetime import datetime, timezone
from multiprocessing import Pool

ROOT = os.path.expanduser("~/.claude/projects")
WORKERS = 4
# Price relative to one uncached input token, as in src/context_usage.rs.
P_READ, P_WRITE_5M, P_WRITE_1H, P_OUT = 0.05, 1.25, 2, 5
MARKS = ('"usage"', '"tool_use"', '"tool_result"', "compact_boundary")


def ts(s):
    try:
        return datetime.fromisoformat(s.replace("Z", "+00:00")).timestamp()
    except (AttributeError, ValueError):
        return 0.0


def text_of(content):
    if isinstance(content, str):
        return content
    return "".join(p.get("text", "") for p in content or [] if isinstance(p, dict))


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


def events(path):
    """One transcript, each request, call result and compaction once.

    A resumed session writes its history into the file again, with the same
    ids. Counting those copies is what made 18.7% of outputs look repeated.
    """
    reqs, out, seen, tools = {}, [], set(), {}
    for line in open(path, errors="ignore"):
        if not any(m in line for m in MARKS):
            continue
        try:
            e = json.loads(line)
        except ValueError:
            continue
        t = e.get("timestamp", "")
        if e.get("subtype") == "compact_boundary":
            if t not in seen:
                seen.add(t)
                out.append(("compact", t))
            continue
        m = e.get("message")
        if not isinstance(m, dict):
            continue
        u, mid = m.get("usage"), m.get("id")
        if u and mid:
            if mid in reqs:
                # Written once per content block; only the last has the full output.
                reqs[mid]["out"] = max(reqs[mid]["out"], u.get("output_tokens", 0))
            else:
                w = u.get("cache_creation_input_tokens", 0)
                w5 = (u.get("cache_creation") or {}).get("ephemeral_5m_input_tokens", 0)
                reqs[mid] = {
                    "id": mid, "t": t, "model": m.get("model"), "in": u.get("input_tokens", 0),
                    "read": u.get("cache_read_input_tokens", 0), "w5": w5, "w1": w - w5,
                    "out": u.get("output_tokens", 0),
                }
                out.append(("req", reqs[mid]))
        for b in m.get("content") if isinstance(m.get("content"), list) else []:
            if not isinstance(b, dict):
                continue
            if b.get("type") == "tool_use":
                tools[b["id"]] = (b.get("name", "?"), b.get("input") or {})
            elif b.get("type") == "tool_result" and b.get("tool_use_id") in tools:
                cid = b["tool_use_id"]
                if cid in seen:
                    continue
                seen.add(cid)
                name, inp = tools[cid]
                raw = b.get("content", "")
                s = text_of(raw)
                images = sum(1 for p in raw if isinstance(p, dict) and p.get("type") == "image") \
                    if isinstance(raw, list) else 0
                if name.startswith("mcp__"):
                    name = "mcp:" + name.split("__")[1]
                h = None
                if name in ("Bash", "Read", "Grep") and len(s) >= 300:
                    h = hashlib.sha1(s.encode(errors="replace")).hexdigest()
                out.append(("result", cid, t, name, len(s), h, cmd_key(inp) if h else "", images))
    return "/subagents/" in path, out


def cause(first, is_sub, compacted, model_changed, gap):
    if compacted:
        return "compaction"
    if first:
        return "subagent start" if is_sub else "new session"
    if model_changed:
        return "model switch"
    return "idle >1h (resume)" if gap > 3600 else "idle 5-60m" if gap > 300 else "other"


def main(days):
    cut = time.time() - days * 86400
    cut_iso = datetime.fromtimestamp(cut, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S")
    paths = glob.glob(f"{ROOT}/*/*.jsonl") + glob.glob(f"{ROOT}/*/*/subagents/**/*.jsonl", recursive=True)
    paths = sorted((p for p in paths if os.path.getmtime(p) >= cut), key=os.path.getsize, reverse=True)
    cost, tok, tools, repeats = (collections.Counter() for _ in range(4))
    causes = collections.defaultdict(lambda: [0, 0])
    requests = images = rep_total = rep_dup = 0
    seen = set()  # a forked session copies its parent's ids into a new file
    with Pool(WORKERS) as pool:
        for is_sub, evs in pool.imap_unordered(events, paths):
            prev, first, compacted, shown = None, True, False, set()
            for e in evs:
                if e[0] == "compact":
                    compacted, shown = True, set()
                elif e[0] == "req":
                    r = e[1]
                    w = r["w5"] + r["w1"]
                    if r["id"] not in seen and r["t"] >= cut_iso:
                        seen.add(r["id"])
                        requests += 1
                        c_write = r["w5"] * P_WRITE_5M + r["w1"] * P_WRITE_1H
                        cost.update(read=r["read"] * P_READ, write=c_write, input=r["in"], output=r["out"] * P_OUT)
                        tok.update(read=r["read"], write=w, input=r["in"], output=r["out"])
                        if w > 20000 and w > r["read"]:
                            changed = prev is not None and prev["model"] != r["model"]
                            gap = ts(r["t"]) - ts(prev["t"]) if prev else 0
                            k = causes[cause(first, is_sub, compacted, changed, gap)]
                            k[0] += 1
                            k[1] += c_write
                    prev, first, compacted = r, False, False
                else:
                    _, cid, t, name, size, h, key, imgs = e
                    dup = h is not None and h in shown
                    if h:
                        shown.add(h)
                    if cid in seen or t < cut_iso:
                        continue
                    seen.add(cid)
                    tools[name] += size
                    images += imgs
                    if h:
                        rep_total += size
                        if dup:
                            rep_dup += size
                            repeats[key] += size

    pct = lambda v, tot: 100 * v / max(tot, 1)
    bill = sum(cost.values())
    print(f"== last {days} days, {requests} requests ==")
    for k in ("read", "write", "input", "output"):
        print(f"{k:6} {tok[k] / 1e6:9.0f}M tokens  {pct(cost[k], bill):5.1f}% of cost")
    print(f"reads per written token: {tok['read'] / max(tok['write'], 1):.0f}")
    print("\n== full cache rebuilds by cause (share of total cost) ==")
    for c, (n, v) in sorted(causes.items(), key=lambda x: -x[1][1]):
        print(f"{c:20} {n:6} {pct(v, bill):5.1f}%")
    print("\n== tool output text by source ==")
    for k, v in tools.most_common(10):
        print(f"{k:22} {v / 1e6:7.1f}M chars {pct(v, sum(tools.values())):5.1f}%")
    print(f"images in tool results: {images}")
    print("\n== byte-identical repeats (Bash/Read/Grep, >=300 chars) ==")
    print(f"{rep_dup / 1e6:.2f}M of {rep_total / 1e6:.0f}M chars ({pct(rep_dup, rep_total):.2f}%)")
    for k, v in repeats.most_common(5):
        print(f"  {k:28} {v / 1e3:6.0f}K")


if __name__ == "__main__":
    if len(sys.argv) > 1 and not sys.argv[1].isdigit():
        sys.exit(__doc__.strip())
    main(int(sys.argv[1]) if len(sys.argv) > 1 else 30)
