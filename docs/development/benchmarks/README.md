# trs Benchmarks

Living laboratory for trs. These benchmarks exist to help us **learn, measure, and iterate**, not to be marketing material or regression gates.

## Why this folder exists

Every CLI in this space (rtk, token-saver, ccp, repomix, claw-compactor, pi)
ships different tradeoffs. Some compress harder, some preserve more signal,
some are faster on specific inputs. Instead of guessing, we run the
comparisons here and let the numbers guide the decisions we make in trs.

The goal is internal knowledge: "what do we actually do better, and where
should we improve?", not to publish a leaderboard.

## What we learned

[`output-cost-findings.md`](../output-cost-findings.md) records where agent cost actually goes, what the output-saver tests showed and how to run the next one.

## What's in here

| Script | Purpose |
|--------|---------|
| [`benchmark.sh`](./benchmark.sh) | Comparative runs against rtk and token-saver on a curated set of real-world commands |
| [`benchmark-real.sh`](./benchmark-real.sh) | Longer, more varied workload (slower, more representative) |
| [`recovery.py`](./recovery.py) | How often a compact output sends the agent back for what it cut, from your own Claude Code transcripts |
| [`transcript_output.py`](./transcript_output.py) | Output tokens per assistant message before vs after the output-saver block, from your own Claude Code transcripts, per model, with a bootstrap 95% CI. Observational and labelled estimated |
| [`output_saver_ab.py`](./output_saver_ab.py) | A/B for the output-saver block with a control: no block, "Answer concisely.", the trs block; isolated `claude -p` runs, style markers, fidelity cases (negation, number, destructive warning), bootstrap CI. Spends usage, refuses without `--yes`; `--dry-run` tests the harness for free |
| [`output_saver_agentic.py`](./output_saver_agentic.py) | Agentic A/B for the output-saver block: tools on, small repo tasks with a test as success check, compares arms (`--arm NAME=FILE`) on `total_cost_usd`, turns, output tokens and success with a bootstrap CI. Parallel (`--jobs`), spend caps (`--total-cap-usd`), no `bypassPermissions` (scoped Bash allowlist). Spends usage, refuses without `--yes` |
| [`output_saver_stale.py`](./output_saver_stale.py) | Fixture for `output_saver_agentic.py --suite stale`: a repo whose docs contradict its code, to score correct answers per arm |
| [`truth.py`](./truth.py) | Whether trs kept what the agent needed. Pipelines sent through the real hook must print what the raw pipeline prints; paths, `file:line` refs, hashes and error lines from the raw output must survive; a plain `tail` cut to trs's size is the control; anchors found only in the middle half of the raw output are scored on their own (BLIND when a cut of 50% or more keeps under half of them). Tokens via tiktoken `o200k_base` when installed |
| [`chain-rewrite.sh`](./chain-rewrite.sh) | Verifies the hook rewriter handles `A && B` chains, pipes, redirections, transparent wrappers (`time`, `nohup`, `noglob`, etc.), and edge cases |

## How to use

```bash
# Quick comparative run (from repo root)
./docs/development/benchmarks/benchmark.sh --all

# Full workload
./docs/development/benchmarks/benchmark-real.sh

# Chain rewriter sanity check (runs in <1s)
./docs/development/benchmarks/chain-rewrite.sh

# Signal survival (exits 1 if any pipeline differs from raw)
python3 docs/development/benchmarks/truth.py
```

All scripts prefer `./target/release/trs` if present (so you're testing your
latest changes), falling back to the `trs` in `$PATH`.

## What these benchmarks are NOT

- Not part of the CI pipeline: runtime varies too much between environments.
- Not reproducible science: network latency, disk cache, and terminal
  buffering all move the needle.
- Not a commitment to future behavior: results change as parsers evolve.

## What they are

Quick, approximate signals that help us answer questions like:

- Did the new chain rewriter regress the simple-command case?
- Is trs's compact formatter faster than rtk's for git status?
- How does `trs ingest --budget` compare to repomix's default output?

When in doubt, **read the output by eye**, not the summary number.

Bytes saved is the easy half. `benchmark.sh` crowns whoever prints the fewest
bytes, so a tool that dropped the failing test's name would win it, and so did
a trs that answered `find src | wc -l` with 14 instead of 241. `truth.py`
exists for that half. The
interesting signal is usually in the cases that surprise you.

## Contributing

If you find a command or workflow where trs underperforms, add a case to the
relevant script and let the numbers speak. That's how we learn.

## Latest truth run

2026-12-30, trs 0.14.0, on this repo, tokens counted with `o200k_base`. This
script asks as an agent other than Claude Code would for `find` and `grep`: it
runs `trs <command>` directly.

**Pipelines through the hook**: 9/9 match raw (1/9 on v0.8.1, before #162:
the hook compressed the producer of any pipeline, so `| grep`, `| wc -l` and
`| jq` parsed trs's summary).

**Anchors** (`kept` is literal anchors, `facts` reads them for meaning,
`buried` is anchors found only in the middle half of the raw output):

| command | raw tok | trs tok | cut | anchors kept | facts | same-size `tail` | buried | flag |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `git log -10` | 991 | 445 | 55% | 100% | 100% | 38% | 100% |  |
| `git log --oneline -30` | 588 | 588 | 0% | 100% | 100% | 100% | 100% |  |
| `git diff HEAD~1` | 408 | 192 | 53% | 50% | 100% | 0% | 100% |  |
| `git diff HEAD~5` | 27172 | 7554 | 72% | 54% | 81% | 59% | 79% |  |
| `git show HEAD --stat` | 109 | 72 | 34% | 100% | 100% | 67% | 100% |  |
| `git status` | 52 | 14 | 73% | 100% | 100% | 100% | 100% |  |
| `ls -la src` | 4096 | 1517 | 63% | 100% | 100% | 35% | 100% |  |
| `find src -name '*.rs'` | 2324 | 265 | 89% | 28% | 28% | 13% | 33% | BLIND |
| `grep -rn 'fn main' src` | 835 | 696 | 17% | 100% | 100% | 72% | 100% |  |
| `grep -rn 'emit_compressed' src` | 228 | 232 | -2% | 100% | 100% | 87% | 100% | GREW |
| `cargo clippy --all-targets` | 24 | 24 | 0% | 100% | 100% | 100% | 100% |  |

0 RISK rows (cut of 90% or more with under 70% of facts), 0 SILENT. What the
flags mean, read by eye:

- `find` over a big tree lists per directory and hides entries behind
  `+N more`: BLIND, the middle of the listing is mostly gone.
- `grep` on a few matches grows by the file headers it groups them under.
- Every row beats a plain `tail` cut to the same size, except where they tie.

Anchor matching tolerates trs regrouping `grep` under file headers and `find`
under directories, so "kept" is a ceiling: a low number is a real loss.

## 0.14.2 against 0.14.1

2027-01-01, both binaries on one machine and one repo state. 0.14.2 is a release of
fixes, so the question is what changed, not how much it saves.

- **Stored outputs**: every file of `tests/fixture_data` through every parser, as text
  and as JSON, plus `clean`, `trim`, `read`, `tail`, `txt2md` and `html2md`. 26,838
  cases, 675 differ. Most are changes made on purpose: `trim`
  and `clean` print only the text, and a link that cannot be looked up is not called
  broken. Two were slips, fixed before the release (#427): `trs --json ls` said `null`
  for plain files, and the JSON of `gh` views came out in another order on every run.
  A third was missed and is in 0.14.2: `parse cargo-test` has the same problem with its
  list of panics. `scripts/diff-release.py` found it; it repeats this comparison and
  checks that an output that differs is at least the same twice.
- **Live commands**: the 36 commands of `corpus.txt` that do not rebuild this repo give
  the same output, apart from times, process ids and log names.
- **The hook**: thousands of commands from real sessions get the same answer.
- `truth.py`: 9/9 pipelines, 0 RISK, 0 SILENT, and the same BLIND and GREW rows as
  0.14.0. `chain-rewrite.sh`: 44/44.
- `compare.py --reps 1`: trs keeps 94% of the facts per command, the most of the six
  tools, with 1 RISK row (`ps aux`) as before. Its share of tokens cut is 81%, not 89%:
  the repo moved, and one `find` that Claude Code runs without trs weighs more now.
- **Time**, best of 12 alternate runs on a busy machine: `trs doctor` 330 to 68 ms,
  `trs txt2md` on 200 KB 786 to 17 ms. `--version`, `git log`, `ls -laR`, `search` and
  `parse logs` moved by about 2 ms or less.

## Context lines in small diffs

`git diff` keeps only the changed lines and each hunk header (it names the
function); the unchanged context lines go. Keeping some was tried against
32 real diffs from this repo (4-500 changed lines each, last 60 commits,
anchors from `truth.py`, tokens counted with o200k_base), by temporarily
varying how many context lines surround each change:

| context lines kept | tokens cut | anchors kept (median) |
|---:|---:|---:|
| 0 (current) | 23.7% | 58.7% |
| 1 | 16.1% | 60.0% |
| 2 | 8.5% | 61.2% |
| 3 (nearly the raw diff) | 1.8% | 64.1% |

One line of context costs 7.6 points of savings for 1.3 points of anchors, and
even the near-raw diff keeps only 64%: the anchors lost are mostly the
`index abc..def` hashes and the `diff --git a/x b/x` paths, which the file
summary replaces on purpose. So the default stays at 0.

## trs against similar tools

2026-12-30, one repo state, all tools on one machine, `--reps 3`. Each tool at
its latest release that day: trs 0.14.0, rtk 1.4.0, squeez 1.52.0, token-saver
4.0.0, token-optimizer 5.13.90, claw-compactor 7.1.0. Reproduce:

```bash
bash docs/development/benchmarks/compare/setup.sh     # builds the others from their clones
python3 docs/development/benchmarks/compare/compare.py
python3 docs/development/benchmarks/compare/compare.py --only trs --caller codex
```

Every hook-based tool runs through its own agent hook: the hook decides
(`hook ms`, paid on every agent call), then the shell runs what it returned
(`exec +ms` over raw). token-optimizer's hook runs after the command and
replaces its output; Claude Code allows that only when the command succeeded, so
its failing test runs come back raw. claw-compactor has no hook, so its text API
compresses the output instead. Anchors are paths, `file:line` refs, hashes and
error lines taken from the raw output. "pipelines" counts the 9 checks from
`truth.py`, compared after whitespace normalization.

The repo state moves with each run: compare tools within a run, not one run with
another.

38 commands, tokens: o200k_base

| tool | tokens cut | anchors kept | RISK | grew | pipelines | hook ms | exec +ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| trs | 89% | 67% | 1 | 0 | 9/9 | 6.2 | 7.0 |
| rtk | 87% | 37% | 1 | 0 | 8/9 | 28.8 | 10.2 |
| token-saver | 10% | 60% | 4 | 0 | 8/9 | 61.8 | 94.6 |
| squeez | 91% | 28% | 2 | 1 | 9/9 | 4.9 | 10.7 |
| token-optimizer | 4% | 82% | 0 | 0 | 9/9 | 70.8 | 0.0 |
| claw-compactor | 57% | 92% | 0 | 2 | n/a | 0.0 | 0.0 |

Per command, so no single command decides the score (`ps aux` alone is 188k of
the raw tokens), with facts read for meaning (`truth.facts`):

| tool | mean cut | median cut | facts kept, mean | facts kept, pooled | commands with no fact left |
|---|---:|---:|---:|---:|---:|
| trs | 27% | 20% | 95% | 72% | 1 |
| rtk | 33% | 36% | 83% | 40% | 3 |
| token-saver | 35% | 31% | 78% | 63% | 2 |
| squeez | 27% | 0% | 73% | 29% | 1 |
| token-optimizer | 9% | 0% | 92% | 81% | 1 |
| claw-compactor | 19% | 16% | 89% | 93% | 0 |

Without `ps aux`, trs cuts 51% and keeps 98% of the facts; rtk 45% and 55%;
squeez 73% and 38%; token-saver 43% and 49%; token-optimizer 17% and 74%;
claw-compactor 16% and 90%.

**trs in other agents.** The table is what Claude Code gets, where `grep`, `find`
and `rg` run without trs since 0.13.0 (#374). Every other agent gets them
compressed (`--caller codex`, one rep): 90% of the tokens cut, 33% mean and
median per command, 92% of the facts kept per command. `find src -name "*.rs"`
goes from 0% to 89%, and `grep -C2` from 0% to 42%.

Per command, `cut / anchors kept`:

| command | raw tok | trs | rtk | token-saver | squeez | token-optimizer | claw-compactor |
|---|---:|---:|---:|---:|---:|---:|---:|
| `grep -n "fn " src/report.rs` | 133 | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% |
| `grep -rn "emit_compressed" src` | 228 | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | -8% / 47% |
| `grep -rn "fn main" src` | 835 | 0% / 100% | 0% / 100% | 46% / 65% | 68% / 42% | 0% / 100% | 17% / 33% |
| `grep -rn -A3 "pub(crate) fn" src/report.rs` | 329 | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 4% / 100% |
| `grep -rn -C2 "is_verbatim_invocation" src` | 2830 | 0% / 100% | 0% / 100% | 37% / 85% | 51% / 13% | 79% / 38% | 13% / 96% |
| `grep -rn "TODO\|FIXME" src` | 596 | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 11% / 33% |
| `rg -n "captures_output" src` | 40 | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | -20% / 33% |
| `git log -5` | 482 | 54% / 100% | 55% / 100% | 80% / 100% | 45% / 86% | 20% / 100% | 37% / 100% |
| `git log -20` | 3320 | 62% / 93% | 63% / 93% | 94% / 43% | 83% / 43% | 65% / 96% | 48% / 86% |
| `git log --oneline -30` | 588 | 0% / 100% | 0% / 100% | 68% / 30% | 58% / 33% | 0% / 100% | 0% / 100% |
| `git log --stat -3` | 456 | 0% / 100% | 0% / 100% | 87% / 33% | 46% / 58% | 0% / 100% | 26% / 100% |
| `git diff HEAD~1` | 408 | 53% / 50% | 12% / 50% | 40% / 50% | 0% / 100% | 0% / 100% | 6% / 100% |
| `git diff HEAD~5` | 27172 | 72% / 54% | 45% / 67% | 28% / 74% | 98% / 11% | 0% / 100% | 10% / 90% |
| `git diff HEAD~3 --stat` | 133 | 28% / 100% | 0% / 100% | 10% / 100% | 0% / 100% | 0% / 100% | 13% / 88% |
| `git show HEAD` | 483 | 51% / 56% | 20% / 56% | 41% / 56% | 28% / 44% | 0% / 100% | 14% / 100% |
| `git show HEAD --stat` | 109 | 34% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 7% / 100% |
| `git show HEAD~2:src/report.rs` | 1618 | 0% / 100% | 0% / 100% | 0% / 100% | 53% / 25% | 0% / 100% | 35% / 100% |
| `git status` | 52 | 73% / 100% | 44% / 100% | 25% / 100% | -12% / 100% | 0% / 100% | 17% / 100% |
| `git branch -a` | 412 | 35% / 50% | 57% / 50% | 87% / 0% | 32% / 0% | 0% / 100% | 20% / 100% |
| `ls -la` | 779 | 58% / 100% | 69% / 100% | 75% / 100% | 0% / 100% | 0% / 100% | 11% / 100% |
| `ls -la src` | 4096 | 63% / 100% | 85% / 35% | 89% / 36% | 78% / 21% | 52% / 100% | 10% / 100% |
| `find src -name "*.rs"` | 2324 | 0% / 100% | 90% / 0% | 92% / 8% | 86% / 13% | 78% / 32% | 13% / 100% |
| `find . -name "*.md" -not -path "./target/*"` | 552 | 0% / 100% | 50% / 82% | 37% / 64% | 33% / 51% | 11% / 100% | 14% / 80% |
| `wc -l src/rewrite.rs src/rewrite_decide.rs src/report.rs src/init.rs` | 38 | 0% / 100% | 40% / 0% | 0% / 100% | 0% / 100% | 0% / 100% | 29% / 100% |
| `tail -50 src/rewrite_decide.rs` | 383 | 0% / 100% | 0% / 100% | 0% / 100% | 35% / 100% | 0% / 100% | 41% / 100% |
| `cargo build` | 24 | 0% / 100% | 0% / 100% | 4% / 100% | 0% / 100% | 0% / 100% | 17% / 100% |
| `cargo clippy --all-targets` | 24 | 0% / 100% | 67% / 100% | 4% / 100% | 0% / 100% | 0% / 100% | 17% / 100% |
| `gh pr list --state all --limit 30` | 1272 | 28% / 57% | 58% / 29% | 1% / 100% | 0% / 100% | 37% / 43% | 13% / 71% |
| `gh pr view 162` | 922 | 4% / 100% | 0% / 100% | 46% / 25% | 0% / 100% | 0% / 100% | 22% / 75% |
| `gh run list --limit 10` | 495 | 32% / 100% | 76% / 100% | 0% / 100% | 0% / 100% | 0% / 100% | 31% / 100% |
| `ps aux` | 188159 | 100% / 0% | 99% / 0% | 0% / 99% | 96% / 6% | 0% / 99% | 69% / 99% |
| `docker ps -a` | 481 | 40% / 31% | 34% / 69% | 33% / 31% | 0% / 100% | 0% / 100% | 32% / 69% |
| `docker images` | 621 | 13% / 100% | 51% / 0% | 92% / 0% | 0% / 100% | 0% / 100% | 24% / 100% |
| `cargo test` | 846 | 74% / 56% | 78% / 67% | 64% / 100% | 76% / 50% | 0% / 100% | 63% / 89% |
| `cargo build` | 24 | 0% / 100% | 0% / 100% | 4% / 100% | 0% / 100% | 0% / 100% | 17% / 100% |
| `bun test` | 551 | 54% / 70% | 57% / 80% | 90% / 40% | 15% / 90% | 0% / 90% | 22% / 100% |
| `pytest` | 372 | 64% / 58% | 63% / 42% | 41% / 92% | 73% / 42% | 0% / 100% | 7% / 100% |
| `pytest -q` | 223 | 40% / 64% | 38% / 45% | 9% / 91% | 0% / 91% | 0% / 91% | 8% / 91% |

Read by eye before trusting a cell:

- **No tool gets both.** squeez cuts the most (91%) and keeps the fewest anchors
  (28%). claw-compactor keeps the most (92%) and cuts 57%. trs cuts 89% and rtk
  87%; trs keeps 67% of the anchors against 37%, and 72% of the facts against 40%.
- **rtk cuts more on a typical command** (36% median against 20%). Part of it is
  a choice: trs leaves Claude Code's searches alone (its median is 33% in agents
  where it does not), and `ls -la` keeps the permissions and date of every file
  (63% cut on `src`, all anchors kept; rtk cuts 85% and keeps 35%).
- **Speed.** squeez and trs decide in about 5 and 6 ms, rtk in 29, token-saver and
  token-optimizer in more than 60. The `exec` column swings by several ms between
  runs, so it orders nothing between trs, rtk and squeez.
- **Pipelines.** rtk and token-saver still rewrite the first command of
  `git status | head -3` and give their summary instead of git's first lines. trs
  had this bug until #162.
- **Where trs cuts little, on purpose.** `gh pr view` keeps the PR body. `git log
  --stat`/`-p`, `tail` and `git show rev:file` are passed through verbatim.
- **Where trs still loses anchors.** On `git diff HEAD~5` rtk keeps 68 of 74
  facts and trs 60, with twice the tokens: past 24 KB trs shares the budget
  between files, code first. `ps aux` keeps the top processes.
- **Zero-anchor rows are not always a loss.** For `ps aux`, the anchors are
  PIDs in a list the agent rarely reads whole, and the full list is one path
  away.

## Other approaches: images and token-oriented formats

Two ideas from outside per-command compression, read on 2026-11-21. Their
figures are their own claims and were not reproduced here. We list them
because they are good work, and because saying why trs does or does not follow
them is part of the measurement.

### Context rendered as images (pxpipe)

A local proxy redraws the bulky part of each request (system prompt, tool
docs, old history) as PNG pages in a 5x8 bitmap font. An image is billed by
pixel area, not by characters, so dense content packs about 3 characters per
image token against about 1 per text token. It reports a 59-70% lower bill on
`claude-fable-5`.

Why trs does not do this:

- **The reader decides.** By its own tables, `claude-opus-5-5` reads 3 of 15
  exact hex IDs from the pages; `claude-sonnet-5-5` and `claude-haiku-5-5` are
  listed as unsupported. Only some models read the pages reliably.
- **Misreads are confident.** In that font `0` and `8` differ by one pixel, and
  a weak reader answers with a plausible wrong ID instead of saying it cannot
  read it. trs promises that its summary never contradicts the real output.
- **Different layer.** It rewrites the whole request; trs shortens what one
  command prints. The two can run together.

What we take from it:

- **Count with the provider, not an estimate.** It sends the uncompressed
  request to the free `count_tokens` endpoint on every call and logs the
  difference. These benchmarks count with `o200k_base` and `trs stats` uses
  bytes/4; neither is the tokenizer that bills a Claude session.
- **Characters per token depend on the content.** It fits a ratio per content
  class (JSON, logs, code, prose) from its own log and falls back to a fixed
  constant when the fit is not trustworthy. Its production data puts dense
  content at about 1.2-1.5 characters per token, far from 4.
- **Compress only where the numbers win, and publish where it fails.** It
  leaves sparse prose as text, and its README has a per-model table of where
  the approach breaks.

### Token-oriented formats (TOON)

TOON keeps YAML-style indentation for nested objects and writes a uniform
array as a table with the field names once. Its published benchmark
(`o200k_base`, 4 models, 244 retrieval questions):

| compared with | uniform arrays | nested data |
|---|---:|---:|
| indented JSON | 42-61% fewer tokens | 15-35% fewer |
| minified JSON | 23-37% fewer | 2-20% more |
| CSV | 3-9% more | CSV cannot hold it |

What that means for trs:

- **The saving is naming the columns once.** trs has that already in `--csv`
  and `--tsv`, and on flat data CSV beats TOON.
- **The 40-60% headline is against indented JSON.** `trs --json` is already
  minified, where TOON wins only on uniform arrays and loses on nested data.
- **YAML is not the saving.** It spends more tokens than minified JSON
  (3,487 against 2,892 in that benchmark).
- **Inside agent loops the saving shrinks.** An end-to-end study on five
  open-weight models (arXiv 2605.29676, "Notation Matters") measured up to 18%
  fewer tokens with TOON at about 9 points less accuracy, plus parse failures
  that carried across turns.

`--json` stays JSON: scripts read it, and structured output is never
rewritten. A header-once table for uniform arrays in `trs json` and
`trs read`, which an agent reads to understand a file, is a candidate once it
is measured (roadmap Phase 2.11).

## Facts, not literal text

2026-11-05, v0.9.1 against the latest release of the closest similar tool, same
corpus, `compare.py --only trs,rtk --reps 3`. The anchor score counted a reworded
line as lost: `tests::x: src/main.rs:65:60: ...` scored as missing the `test x ...
FAILED` it replaces. `truth.facts` reads the output for meaning, for every tool alike:

- a line counts as a diagnostic by its shape (`error:`, `FAILED`, `panicked at`),
  not by holding the word `fail`, and it survives when most of its words do;
- `index` blob hashes stop counting;
- a Docker row can be reached by either of its two names.

RISK, BLIND and `tail-wins` now use facts, so they are not comparable with the
sections below. `anchors kept` stays as the old literal column.

| | trs 0.9.1 | rtk 1.1.0 |
|---|---:|---:|
| tokens cut, whole corpus | 87% | 83% |
| mean cut per command | 32% | 34% |
| median cut per command | 23% | 33% |
| facts kept, mean per command | 91% | 80% |
| facts kept, pooled | 57% | 46% |
| commands with no fact left | 1 | 4 |
| RISK rows | 2 | 1 |
| pipelines | 9/9 | 8/9 |
| hook ms | 5.2 | 18.2 |

`ps aux` and `git diff HEAD~5` hold 80% of the corpus tokens, so per-command scores
say more than the totals. The real loss is `git diff HEAD~5`: 99% cut, 94 of 367
facts, and BLIND. The corpus runs on this repo, so its diffs move with each commit.

## Do agents go back to an output?

2026-11-05, `recovery.py --since 2026-06-01`, 2,594 transcripts, next 5 calls. Of
35,130 calls, 1.2% asked for the same output again and 1.8% drilled in with a
narrower command.

| family | calls | re-fetched | tee | bypass | repeat | drill |
|---|---:|---:|---:|---:|---:|---:|
| git show | 173 | 26.0% | 0 | 2 | 2 | 41 |
| git diff | 2695 | 22.2% | 10 | 31 | 7 | 549 |
| git status | 1934 | 9.9% | 1 | 161 | 29 | 0 |
| git log | 5577 | 1.8% | 11 | 12 | 33 | 44 |
| gh pr | 2887 | 0.9% | 3 | 24 | 0 | 0 |
| ls | 6634 | 0.6% | 4 | 29 | 10 | 0 |
| git branch | 1129 | 0.6% | 1 | 6 | 0 | 0 |
| grep | 12773 | 0.3% | 8 | 14 | 16 | 0 |

This has no control: a transcript does not say whether trs cut that output, and
agents narrow a diff or pipe `git status` out of habit too. It ranks families; it
does not price a cut. The calls span many trs versions.

## A large diff shares a budget

2026-11-05, same corpus after the change. Past 500 change lines, `git diff` used to
print a file list and nothing else. It now has one renderer and a 24 KB budget of
hunks, with no threshold: code shares it fairly, generated files get what the code
leaves, and each hunk of a large file gets a share. A diff that fits prints whole.
Each cut says `[trs: N lines omitted]`, and the raw output is saved.

| `git diff HEAD~5` | tokens cut | facts kept |
|---:|---:|---:|
| trs before | 99% | 94 of 367 |
| trs now | 85% | 152 of 383 |
| rtk 1.1.0 | 85% | 155 of 383 |

| | before | now | rtk 1.1.0 |
|---|---:|---:|---:|
| tokens cut, whole corpus | 87% | 84% | 84% |
| facts kept, pooled | 57% | 61% | 46% |
| facts kept, mean per command | 91% | 92% | 79% |
| RISK rows | 2 | 1 | 1 |

The whole-corpus cut fell because that one diff now spends tokens on code. BLIND
stays on that row: 24 KB cannot carry the middle of a 2,500-line diff.

`truth.py` adds SILENT: under 70% of facts kept with no way back named. No row has
it. Zero context lines in small diffs stays as measured above: nothing is noted
there, because the file itself is the way back.

`git branch -a` drops nothing to gain ground. The tool that cuts more here prints
`... +20 more` and hides real branches, so trs only nests repeated prefixes.

## trs alone on main after v0.10.3

2026-11-22, same corpus and command as below, main at 031dc0a (v0.10.3 plus
unindented diff lines and `gh issue view`). Checks that the post-release fixes
kept every pipeline and fact.
`truth.py`: 9/9 pipelines match, 0 RISK rows, 0 SILENT rows, 1 BLIND row
(`find src -name '*.rs'`). `compare.py`: 1 RISK row (`ps aux`). `chain-rewrite.sh`: 43/43.

| | tokens cut | anchors kept | facts kept |
|---|---:|---:|---:|
| all 38 commands (token-weighted) | 87% | 57% | 66% |
| mean per command | 34% | | 93% |
| median command | 31% | | |

The BLIND row is the repo, not the compressor: v0.10.0 built and run on this
same state prints the same `find` output byte for byte. Since v0.10.0, 36 files
left `src/` and 5 arrived (273 to 242), so different names land in the middle,
which the per-folder cap (12 names, then `+N more` and the path to the full
output) hides. `git diff HEAD~5` is 29,567 raw tokens in this run (12,687 on v0.10.0),
which pulls the pooled anchor and fact scores down and the pooled cut up.

## trs alone on v0.10.0

2026-11-05, same corpus and command as below. This is what usetrs.dev shows.
`truth.py`: 9/9 pipelines match, 0 RISK rows, 0 SILENT rows, 0 BLIND rows.
`compare.py`: 1 RISK row (`ps aux`). `chain-rewrite.sh`: 43/43.
Startup: 3.05 ms median over 300 runs of `trs --version`.

| | tokens cut | anchors kept | facts kept |
|---|---:|---:|---:|
| all 38 commands (token-weighted) | 83% | 62% | 71% |
| mean per command | 31% | 79% | 94% |
| median command | 27% | | |
| commands cut by half or more | 11 of 38 | | |

The repo moved under the corpus, not the compressor: v0.9.2 run on this same
state matches v0.10.0 on 36 of 37 distinct commands, and the other is `ps aux`,
which changes between runs. `git diff HEAD~5` is now 12,687 raw tokens, not
53,587, so it cuts 38% instead of 85% and weighs less in the pooled row.
`gh run list` keeps 0 of the 2 anchors found in this run; v0.9.2 does the same.

## trs alone on v0.9.2

2026-11-05, same corpus and command as below.
`truth.py`: 9/9 pipelines match, 0 RISK rows, 0 SILENT rows, 1 BLIND row
(`git diff HEAD~5`). `compare.py`: 1 RISK row (`ps aux`). `chain-rewrite.sh`: 43/43.
Startup: 3.61 ms median over 300 runs of `trs --version`.

| | tokens cut | anchors kept | facts kept |
|---|---:|---:|---:|
| all 38 commands (token-weighted) | 84% | 55% | 63% |
| mean per command | 32% | 84% | 92% |
| median command | 24% | | |
| commands cut by half or more | 11 of 38 | | |

The cut fell from 85% on v0.9.1 by design: `git diff HEAD~5` now prints code from
every file instead of a file list. The site shows that row in place of
`git diff HEAD~1`, since a large diff no longer becomes a summary.

## trs alone on v0.9.1

2026-11-04, same corpus and command as below. This is what usetrs.dev shows.
`truth.py`: 9/9 pipelines match, 1 RISK row (`git diff HEAD~5`), 0 BLIND rows.
`chain-rewrite.sh`: 43/43. Startup: 3.65 ms median, against 3.6 ms on v0.9.0 with
the same loop.

| | tokens cut | anchors kept |
|---|---:|---:|
| all 38 commands (token-weighted) | 85% | 62% (mean 84% per command) |
| median command | 27% | |
| commands cut by half or more | 13 of 38 | |

Do not compare the rows without `ps aux` to v0.9.0 (44% then, 61% now): the corpus
runs on this repo, and `git diff HEAD~5` grew past the 500-changed-line limit, so
it became a file summary (22,799 to 640 tokens, 97% cut). That row is the RISK:
the file list plus the path to the raw output, not the changes. Corrections that
trade savings for truth do not show in this corpus: it has no `make` target and no
translated `git status`.

### Rereads: measured, not built

A cache for repeated reads looked large because `sed` and `cat` are 38% of what
agents receive. Over 40 days of transcripts (233 MB of tool output, deduplicated by
tool-use id, since a resumed session repeats its history):

| shape | share of tool output |
|---|---:|
| same command, same output | 0.04% |
| `sed -n` range already seen in full | 0.07% |
| `sed -n` lines already seen, upper bound | 0.15% |

Agents read each range once, and a cache would claim "unchanged" to an agent whose
context was compacted. Counting lines without that deduplication gives a false 7%.

Measured again on 2026-12-31 with a wider net (any command, any five equal lines
in a row): 1.7% of the text was still in the conversation, and 13.9% had been
read before a compaction. Same decision:
[context cost](../context-cost-research.md#lines-the-agent-had-already-read).

## trs alone on v0.9.0

2026-11-04, same corpus, this repo's state that day, `compare.py --only trs
--reps 1`, tokens counted with o200k_base. This is what usetrs.dev shows.
`truth.py`: 9/9 pipelines match, 0 RISK rows, 1 BLIND row (`git diff HEAD~1`).
`chain-rewrite.sh`: 43/43.

| | tokens cut | anchors kept |
|---|---:|---:|
| all 38 commands (token-weighted) | 84% | 64% (mean 84% per command) |
| without `ps aux` | 44% | |
| median command | 29% | |
| commands cut by half or more | 11 of 38 | |

### The "up to 60%" on usetrs.dev

The site said ~70% until v0.8.10. That came from 2026-10-21 data, before `trs
stats` left failed runs and outputs over 30 KB out of its totals. Measured
again on 2026-11-04, from the author's history:

| window | commands | saved |
|---|---:|---:|
| all history (203 days) | 84,325 | 58% |
| 90 days | 25,730 | 48% |
| 30 days | 6,030 | 24% |
| 7 days | 1,370 | 35% |

The windows swing with the work: a month of low-output commands saves little.
"Up to 60%" is a ceiling from the history, on the output trs handles, not on
the bill: see [`output-cost-findings.md`](../output-cost-findings.md). Quote the
table above for a given command. With oversized outputs counted back in, 30 days is 58%, but a few
huge outputs carry that number.

## trs alone on v0.8.9

2026-10-21, same corpus (now 38 commands: `docker ps -a` and `docker images`
were added), this repo's state that day, `compare.py --only trs --reps 3`,
tokens counted with o200k_base.

| | tokens cut | anchors kept |
|---|---:|---:|
| all 38 commands (token-weighted) | 81% | 65% (mean 88% per command) |
| without `ps aux` | 39% | |
| median command | 28% | |
| commands cut by half or more | 12 of 38 | |

`ps aux` is 97,702 of the 139,322 raw tokens, so the headline figure is mostly
that one row. Every number here moves with the repo state: the September run
had a 40k-token `git diff HEAD~5` (98% cut) where this one has 7.7k (26%).
Quote the per-command rows, not one percentage.

The ~70% that usetrs.dev showed then was a different measurement: the author's history over 30
days (2026-10-21), only commands run by agents through a hook (3,259, 10.4M
input tokens): 73.3% saved. `trs stats --days 30` shows 68.9% over 8,359
commands because it also counts test suites and hand-typed runs (3,649 of them
are test noise, such as another project's tests calling `trs digest`). Same
caveat as the table: a few verbose outputs carry the total. Without the top 1%
of outputs it is 58.7%, the median command saves 1%, and the last 7 days were
23.6%.
