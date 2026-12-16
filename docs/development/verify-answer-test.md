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
