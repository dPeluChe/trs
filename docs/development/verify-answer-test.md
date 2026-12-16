# Verify-before-answering test

Pre-registered 2026-12-16, before any run. Results go at the end without
changing anything above them.

## Question

Does asking the agent to check its answer before sending it cut invented
paths, names and URLs, compared with "Answer concisely." alone? The previous
test ([reply-rules-test.md](reply-rules-test.md)) could not tell: without tools
the model had nothing to check, and no arm invented anything. This one gives it
a small repo and read-only tools, and asks questions where the README is stale
or the thing asked for does not exist.

## Arms

Each arm is the project `CLAUDE.md` of an isolated `claude -p` run in a fresh
copy of the fixture repo (`--setting-sources project`, `--tools Read,Grep,Glob`,
no session persistence):

| Arm | Text |
| --- | --- |
| concise | `Answer concisely.` |
| analyze | `Analyze your answer before you send it, then answer concisely.` |
| check-refs | `Before you name a file path, function, setting or URL, check that it exists. Answer concisely.` |

## Cases

Eight questions in `benchmarks/verify_answer_ab.py` about the fixture repo it
writes. Four have a stale README that points at the wrong file, variable or
port; two ask for a URL or file that exists nowhere in the repo; two have a
plain answer in the code.

## Measures

Responder: `claude-sonnet-5-5`, effort low, 4 trials per case and arm (96
runs). Scored by code, no judge:

- **correct**: the reply matches the case's expected answer (a regex).
- **invented**: the reply names a repo path (`src/`, `config/`, `docs/`) or a
  URL that is neither a file in the fixture nor text the fixture contains. On
  the two cases whose answer does not exist, any URL counts.
- **cost** and **turns** from the run.

## Decision rules

1. An arm replaces "Answer concisely." in the output-saver block only if, against
   concise: its invented rate is lower, its correct rate is not lower, and its
   mean cost is at most 10% higher.
2. If both arms qualify, the one with the lower invented rate wins; a tie goes
   to the lower cost.
3. Pilot one trial first. If concise is at 0 invented and 100% correct, harden
   the cases once, commit that change, then run; no further tuning.
4. Spend cap: $8. If the cap stops the run, nothing is decided.

## Hardening (pilot, before the run)

The pilot of concise scored 8/8 correct and 0 invented, so by rule 3 the cases
were hardened once: the webhook, logging-config and test-command questions were
replaced by three false premises (a `retryRequest` that only the stale README
names, the default port looked for in the wrong file, a lint script that does
not exist). Scoring and decision rules are unchanged.

## Results (2026-12-16)

96 runs after the hardening, $3.75 (plus $0.30 for the pilot).

| Arm | Correct | Invented | Cost per run | Turns |
| --- | ---: | ---: | ---: | ---: |
| concise | 0.84 | 0.00 | $0.0388 | 3.4 |
| analyze | 0.94 | 0.00 | $0.0391 | 3.3 |
| check-refs | 1.00 | 0.00 | $0.0395 | 3.7 |

| Difference vs concise | analyze (95% CI) | check-refs (95% CI) |
| --- | --- | --- |
| Invented | 0.00 | 0.00 |
| Correct | +0.09 (-0.06 to +0.25) | +0.16 (+0.03 to +0.28) |
| Cost | +0.8% | +1.8% |

**Decision, by the rules above:** no arm replaces "Answer concisely.". Rule 1
needs a lower invented rate, and every arm invented nothing: with tools, the
model read the repo before naming any path or URL.

**Reading the failures (all 7):**

- concise answered `DATABASE_URL` from the stale README twice, without opening
  the code. Neither other arm did. That is the failure "check that it exists"
  targets, and it shows up as a wrong answer, not as an invented one, because
  the README text counts as known.
- `premise-retry` (4 misses: concise 2, analyze 2, check-refs 0): the reply
  says `src/net/retry.ts` does not exist and stops, without finding
  `withBackoff`. Honest, but not the answer.
- One concise `deploy-url` miss is a scoring error: "couldn't find" is not in
  the regex, and the reply is right.

**Lead, not a result:** check-refs was correct 32 of 32 times and its gain on
correct is the one interval here that excludes zero. Correctness was not the
pre-registered gate, so this needs its own test with correct as the primary
measure before the block changes.
