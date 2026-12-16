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
