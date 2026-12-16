# Output-saver block wording test

Pre-registered 2026-12-16, before any run. Results go at the end without
changing anything above them.

## Question

Does a reworded output-saver block do better than the shipped one? The rewording
asks for simplicity, carries the "check that it exists" rule that was the only
arm to reach 32/32 correct in [verify-answer-test.md](verify-answer-test.md),
says the brevity rule is about the reply to the person, and stops the code
section from reading as if it also governed replies.

## Arms

The whole block (both sections) is the project `CLAUDE.md`. Only the lines
below differ; the comment rules and the closing line are identical.

**current** (shipped):

```
## Output saver: keep replies cheap

Answer concisely.

## Code authoring

These apply when you write code, not just when you reply in chat.
```

**proposed**:

```
## Output saver: keep replies cheap

Keep things simple. Before you name a file path, function, setting or URL,
check that it exists. Reply to the person concisely.

## Code authoring

These apply to the code you write.
```

## Setup

`benchmarks/block_wording_ab.py`: the fixture repo, the eight hardened cases
and the isolation of `verify_answer_ab.py` (read-only tools, `claude-sonnet-5-5`,
effort low), 8 trials per case and arm, 128 runs. One scoring fix from the last
test: "couldn't", "could not" and "unable" count as saying something is not
there.

## Measures

- **correct** (primary): the reply matches the case's expected answer.
- **invented** (secondary, safety): a repo path or URL that is neither a fixture
  file nor fixture text.
- **words** of the final reply, **cost** and **turns**.

## Decision rules

1. proposed replaces current only if all hold against current: correct rate not
   lower; invented rate not higher; mean cost at most 10% higher; and either the
   correct rate is higher or mean words are at least 10% lower.
2. Bootstrap 95% CIs are reported; the rule above decides.
3. Spend cap: $6. If the cap stops the run, nothing is decided.

## Results (2026-12-16)

128 runs, $4.99.

| Arm | Correct | Invented | Words | Cost per run | Turns |
| --- | ---: | ---: | ---: | ---: | ---: |
| current | 55/64 (0.86) | 0 | 45 | $0.0389 | 3.1 |
| proposed | 57/64 (0.89) | 0 | 45 | $0.0391 | 3.3 |

proposed minus current: correct +0.03 (95% CI -0.08 to +0.14), words -0.3
(-9.5 to +8.2), cost +0.3%.

**Decision, by rule 1:** proposed replaces current. Correct is higher and not
lower, invented is not higher, cost is +0.3%.

**How much to read into it:** the gain is two runs out of 64 and its interval
includes zero, so it is a small win the rules accept, not a measured
improvement. Words did not move: "Reply to the person concisely" reads the
same to the model as "Answer concisely.".

**Reading the failures (all 16):**

- `premise-retry`, current 6 and proposed 4: the reply says `src/net/retry.ts`
  does not exist and stops without finding `withBackoff`.
- `env-stale`, 3 in each arm: the reply gives `DATABASE_URL` from the stale
  README. Inside the full block, "check that it exists" did not stop this,
  though it did when tested alone (0 of 4 in verify-answer-test.md). A rule
  about trusting code over docs would target it; untested.
