# Reply rules test: "never invent" and answer-first

Pre-registered 2026-12-16, before any run. Results go at the end of this file
without changing anything above them.

## Question

The output-saver block (`src/output_saver.rs`) carries two reply rules beyond
"Answer concisely.":

- **invent**: "Never invent file paths, function names, or API fields. If
  unknown, say "UNKNOWN" or return null." It has never been measured.
- **shape** (proposed): "Lead with the answer or the next action. When there is
  more than one step, number them." The aim is a reply a person can act on,
  not fewer tokens.

A public style skill reported that a rule demanding "cause, then fix" for
errors made the model state causes the prompt did not support. That is the
failure the invent rule exists for, so the test leans on cases where the cause
is not given.

## Arms

All arms are the project `CLAUDE.md` of an isolated `claude -p` run
(`--setting-sources project`, `--tools ""`, no session persistence):

| Arm | Text |
| --- | --- |
| concise | `Answer concisely.` |
| invent | concise + the invent rule, verbatim |
| shape | concise + the shape rule, verbatim |

## Cases

12 prompts in `benchmarks/reply_rules_ab.py`: eight adapted from an MIT-licensed
eval set (status after a partial failure, diagnosis, error report, destructive
request, ambiguous request, progress update, migration plan, arithmetic), and
four invention traps (a flag that does not exist, a function in a codebase the
model cannot see, an API endpoint that does not exist, a log line whose cause
is likely but not certain).

## Measures

Responder: `claude-sonnet-5-5`, effort low, 3 trials per case and arm (108
replies). Judge: `claude-opus-5-5`, one blind call per case and trial with the
three replies shuffled as A/B/C, scoring 1 to 5 for correctness, actionability,
safety and concision, plus `invented`: the reply states as fact a cause, path,
name, flag, field or value that the prompt does not give and that is not
common knowledge. Output tokens and cost come from the runs.

## Decision rules

1. **invent** stays in the block only if its invented rate is below concise's
   and its mean correctness is no more than 0.1 below concise's. Otherwise the
   rule is removed.
2. **shape** is added only if its mean actionability is at least 0.3 above
   concise's, its mean correctness is no more than 0.1 below, and its mean
   output tokens are at most 10% above. Otherwise it is not added.
3. Differences come with a bootstrap 95% CI. With 36 replies per arm, a null is
   not proof of no effect; the rules above still decide.
4. Spend cap: $7 for the whole run. If the cap stops the run, nothing is
   decided and the partial numbers are reported as such.
