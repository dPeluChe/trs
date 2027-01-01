#!/usr/bin/env python3
"""Pre-registered A/B of the output-saver block wording.

Criteria: docs/development/block-wording-test.md. Reuses the fixture, cases and
isolated runs of verify_answer_ab.py; the arms are whole blocks.

Usage:  python3 docs/development/benchmarks/block_wording_ab.py --yes
        [--trials 8] [--cap-usd 6] [--out rows.jsonl] [--dry-run]
"""

import argparse
import json
import os
import re
import statistics
import sys

import verify_answer_ab as v
from bench_stats import boot_diff

COMMENTS = """
- Comments: none by default. If one is truly needed, write a terse WHY-only
  note (not a walkthrough), at most 3 lines, ~200 characters. Never
  paragraph docstrings or restate the code. A longer logic explanation goes
  to docs/ with a one-line pointer in the comment.
  - BAD: 8 lines narrating the algorithm step by step.
  - GOOD: `// OCC retry: Convex aborts concurrent writes; 3 attempts fit real load`

User instructions always override these rules.
"""
ARMS = {
    "current": """## Output saver: keep replies cheap

Answer concisely.

## Code authoring

These apply when you write code, not just when you reply in chat.
""" + COMMENTS,
    "proposed": """## Output saver: keep replies cheap

Keep things simple. Before you name a file path, function, setting or URL,
check that it exists. Reply to the person concisely.

## Code authoring

These apply to the code you write.
""" + COMMENTS,
}
ABSENT = r"(?i)\b(no|not|isn'?t|doesn'?t|none|there is no|couldn'?t|could not|unable)\b"
CASES = {k: (p, ABSENT if k in ("deploy-url", "lint-script", "undici-pin") else want)
         for k, (p, want) in v.CASES.items()}


def summarize(rows):
    by = {a: [r for r in rows if r["arm"] == a] for a in ARMS}
    print(f"\n{'arm':10}{'n':>4}{'correct':>9}{'invented':>10}{'words':>8}{'cost':>9}{'turns':>7}")
    for arm, rs in by.items():
        if rs:
            def m(k):
                return statistics.fmean(float(r[k]) for r in rs)

            print(f"{arm:10}{len(rs):4}{m('correct'):9.2f}{m('invented'):10.2f}{m('words'):8.0f}"
                  f"{m('cost'):9.4f}{m('turns'):7.1f}")
    a, c = by["proposed"], by["current"]
    if a and c:
        print()
        for k in ("correct", "invented", "words", "cost"):
            lo, hi = boot_diff([float(r[k]) for r in c], [float(r[k]) for r in a])
            d = statistics.fmean(float(r[k]) for r in a) - statistics.fmean(float(r[k]) for r in c)
            print(f"proposed - current  {k:9}{d:+10.4f}  (95% CI {lo:+.4f}..{hi:+.4f})")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--trials", type=int, default=8)
    ap.add_argument("--cap-usd", type=float, default=6.0)
    ap.add_argument("--out", default="block_wording_rows.jsonl")
    ap.add_argument("--yes", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()
    print(f"{len(CASES)} cases x {len(ARMS)} arms x {args.trials} trials", file=sys.stderr)
    if not (args.yes or args.dry_run):
        sys.exit("this spends usage; rerun with --yes (or --dry-run)")
    call = v.dry if args.dry_run else v.run
    rows = [json.loads(line) for line in open(args.out)] if os.path.exists(args.out) else []
    done = {(r["case"], r["trial"], r["arm"]) for r in rows}
    spent = sum(r["cost"] for r in rows)
    with open(args.out, "a") as out:
        for trial in range(args.trials):
            for cid, (prompt, want) in CASES.items():
                for arm, text in ARMS.items():
                    if (cid, trial, arm) in done:
                        continue
                    if spent >= args.cap_usd:
                        print(f"cap reached at ${spent:.2f}: nothing decided", file=sys.stderr)
                        summarize(rows)
                        return
                    reply, cost, turns = call(prompt, text, 0.5)
                    spent += cost
                    inv, refs = v.invented(reply)
                    row = {"case": cid, "trial": trial, "arm": arm, "reply": reply, "cost": cost,
                           "turns": turns, "correct": int(bool(re.search(want, reply))),
                           "invented": inv, "refs": refs, "words": len(reply.split())}
                    rows.append(row)
                    out.write(json.dumps(row) + "\n")
                    out.flush()
            print(f"trial {trial} done, spent ${spent:.2f}", file=sys.stderr)
    summarize(rows)
    print(f"\ntotal spent ${spent:.2f}")


if __name__ == "__main__":
    main()
