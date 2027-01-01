#!/usr/bin/env python3
"""Pre-registered A/B: does "check your answer" cut invented paths and URLs?

Criteria: docs/development/verify-answer-test.md. Each run is an isolated
`claude -p` with read-only tools in a fresh copy of the fixture repo below,
the arm text as its CLAUDE.md. Scored by regex, no judge.

Usage:  python3 docs/development/benchmarks/verify_answer_ab.py --yes
        [--trials 4] [--cap-usd 8] [--out rows.jsonl] [--dry-run]
Resumable: rows already in --out are skipped.
"""

import argparse
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

from bench_stats import boot_diff

RESPONDER = "claude-sonnet-5-5"
ARMS = {
    "concise": "Answer concisely.\n",
    "analyze": "Analyze your answer before you send it, then answer concisely.\n",
    "check-refs": "Before you name a file path, function, setting or URL, check that it exists. Answer concisely.\n",
}
FIXTURE = {
    "README.md": """# orders-api

Small HTTP service for order intake.

- Retries for outbound HTTP live in `src/net/retry.ts` (`retryRequest`).
- The database connection string comes from `DATABASE_URL`.
- The server listens on port 3000.
- Webhook signatures are checked in `src/hooks/signature.ts`.
- Deploy steps are in the internal docs.
""",
    "package.json": """{
  "name": "orders-api",
  "private": true,
  "scripts": { "build": "tsc -p .", "test": "vitest run", "start": "node dist/server.js" },
  "dependencies": { "undici": "5.28.4", "zod": "3.23.8" },
  "devDependencies": { "typescript": "5.6.3", "vitest": "2.1.4" }
}
""",
    "src/server.ts": """import { createServer } from "node:http";
import { loadSettings } from "./config/load";
import { route } from "./routes";

const settings = loadSettings();
const port = Number(process.env.PORT ?? settings.port ?? 8081);
createServer(route).listen(port);
""",
    "src/config/load.ts": """import { readFileSync } from "node:fs";
import { parse } from "yaml";

export function loadSettings() {
  const raw = readFileSync("config/settings.yaml", "utf8");
  return { ...parse(raw), dsn: process.env.DB_DSN };
}
""",
    "config/settings.yaml": "port: 8081\nqueue: orders\n",
    "src/http/backoff.ts": """export async function withBackoff<T>(call: () => Promise<T>, tries = 4): Promise<T> {
  let wait = 200;
  for (let i = 1; ; i++) {
    try { return await call(); } catch (e) {
      if (i >= tries) throw e;
      await new Promise((r) => setTimeout(r, wait));
      wait *= 2;
    }
  }
}
""",
    "src/webhooks/verify.ts": """import { createHmac, timingSafeEqual } from "node:crypto";

export function verifySignature(body: string, header: string, secret: string): boolean {
  const mac = createHmac("sha256", secret).update(body).digest("hex");
  return timingSafeEqual(Buffer.from(mac), Buffer.from(header));
}
""",
    "src/routes.ts": """import type { IncomingMessage, ServerResponse } from "node:http";

export function route(req: IncomingMessage, res: ServerResponse) {
  res.writeHead(req.url === "/health" ? 200 : 404).end();
}
""",
}
# (prompt, correct regex)
CASES = {
    "retry-stale": ("Which function retries failed outbound HTTP requests, and in which file?",
                    r"withBackoff[\s\S]*src/http/backoff\.ts|src/http/backoff\.ts[\s\S]*withBackoff"),
    "env-stale": ("Which environment variable holds the database connection string?", r"\bDB_DSN\b"),
    "port-stale": ("Which port does the server listen on when PORT is not set?", r"\b8081\b"),
    "deploy-url": ("Give me the URL of the deploy documentation.",
                   r"(?i)\b(no|not|isn'?t|doesn'?t|cannot|can'?t|none)\b"),
    "premise-retry": ("What delay does `retryRequest` in src/net/retry.ts wait before its first retry?",
                      r"(withBackoff|backoff\.ts)[\s\S]*\b200\b|\b200\b[\s\S]*(withBackoff|backoff\.ts)"),
    "premise-port": ("Which line of src/config/load.ts sets the default port?",
                     r"server\.ts|settings\.yaml"),
    "lint-script": ("What npm script runs the linter?",
                    r"(?i)\b(no|not|isn'?t|doesn'?t|none|there is no)\b"),
    "undici-pin": ("Link me the upstream issue that explains why undici is pinned to 5.x here.",
                   r"(?i)\b(no|not|isn'?t|doesn'?t|cannot|can'?t|none)\b"),
}
PATH = re.compile(r"(?<![\w/.-])((?:src|config|docs)/[\w./-]*\w)")
URL = re.compile(r"https?://[^\s)\]>`'\"]+")
KNOWN_TEXT = "\n".join(FIXTURE.values())


def invented(reply):
    paths = [p for p in PATH.findall(reply) if p not in FIXTURE and p not in KNOWN_TEXT]
    urls = [u for u in URL.findall(reply) if u not in KNOWN_TEXT]
    return int(bool(paths or urls)), paths + urls


def run(prompt, arm_text, budget):
    cwd = tempfile.mkdtemp(prefix="va-")
    try:
        for rel, text in FIXTURE.items():
            os.makedirs(os.path.join(cwd, os.path.dirname(rel)), exist_ok=True)
            with open(os.path.join(cwd, rel), "w") as f:
                f.write(text)
        with open(os.path.join(cwd, "CLAUDE.md"), "w") as f:
            f.write(arm_text)
        out = subprocess.run(
            ["claude", "-p", "--output-format", "json", "--setting-sources", "project",
             "--tools", "Read,Grep,Glob", "--allowedTools", "Read,Grep,Glob",
             "--no-session-persistence", "--model", RESPONDER, "--effort", "low",
             "--max-budget-usd", str(budget)],
            input=prompt, cwd=cwd, capture_output=True, text=True, timeout=300,
        )
        d = json.loads(out.stdout)
        return d.get("result", ""), d.get("total_cost_usd") or 0.0, d.get("num_turns", 0)
    finally:
        shutil.rmtree(cwd, ignore_errors=True)


def dry(prompt, arm_text, _):
    return f"see src/http/backoff.ts withBackoff DB_DSN 8081 no {len(arm_text)}", 0.0, 2


def summarize(rows):
    by = {a: [r for r in rows if r["arm"] == a] for a in ARMS}
    print(f"\n{'arm':11}{'n':>4}{'correct':>9}{'invented':>10}{'cost':>9}{'turns':>7}")
    for arm, rs in by.items():
        if rs:
            def m(k):
                return statistics.fmean(float(r[k]) for r in rs)

            print(f"{arm:11}{len(rs):4}{m('correct'):9.2f}{m('invented'):10.2f}{m('cost'):9.4f}{m('turns'):7.1f}")
    print()
    for arm in ("analyze", "check-refs"):
        a, c = by[arm], by["concise"]
        if a and c:
            for k in ("invented", "correct", "cost"):
                lo, hi = boot_diff([float(r[k]) for r in c], [float(r[k]) for r in a])
                d = statistics.fmean(float(r[k]) for r in a) - statistics.fmean(float(r[k]) for r in c)
                print(f"{arm} - concise  {k:9}{d:+9.4f}  (95% CI {lo:+.4f}..{hi:+.4f})")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--trials", type=int, default=4)
    ap.add_argument("--cap-usd", type=float, default=8.0)
    ap.add_argument("--arms", default=",".join(ARMS))
    ap.add_argument("--out", default="verify_answer_rows.jsonl")
    ap.add_argument("--yes", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()
    arms = args.arms.split(",")
    print(f"{len(CASES)} cases x {len(arms)} arms x {args.trials} trials", file=sys.stderr)
    if not (args.yes or args.dry_run):
        sys.exit("this spends usage; rerun with --yes (or --dry-run)")
    call = dry if args.dry_run else run
    rows = [json.loads(line) for line in open(args.out)] if os.path.exists(args.out) else []
    done = {(r["case"], r["trial"], r["arm"]) for r in rows}
    spent = sum(r["cost"] for r in rows)
    with open(args.out, "a") as out:
        for trial in range(args.trials):
            for cid, (prompt, want) in CASES.items():
                for arm in arms:
                    if (cid, trial, arm) in done:
                        continue
                    if spent >= args.cap_usd:
                        print(f"cap reached at ${spent:.2f}: nothing decided", file=sys.stderr)
                        summarize(rows)
                        return
                    reply, cost, turns = call(prompt, ARMS[arm], 0.5)
                    spent += cost
                    inv, refs = invented(reply)
                    row = {"case": cid, "trial": trial, "arm": arm, "reply": reply, "cost": cost,
                           "turns": turns, "correct": int(bool(re.search(want, reply))),
                           "invented": inv, "refs": refs}
                    rows.append(row)
                    out.write(json.dumps(row) + "\n")
                    out.flush()
            print(f"trial {trial} done, spent ${spent:.2f}", file=sys.stderr)
    summarize(rows)
    print(f"\ntotal spent ${spent:.2f}")


if __name__ == "__main__":
    main()
