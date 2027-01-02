# `trs ingest`: project digest for AI agents

`trs ingest` walks a repo and produces a compact, token-budget-aware
Markdown digest of the codebase (structure + key files + signatures),
ready to paste into an AI agent's context.

## Quick reference

```bash
trs ingest                      # write digest, print path to stdout
trs ingest --budget 128k        # fit to token budget (signatures first)
trs ingest --deps               # dependency graph only, no content
trs ingest --symbols            # add a flat symbol → file index
trs ingest --changed            # only files with uncommitted changes
trs ingest --since-last         # only files changed since last ingest
trs ingest --fresh              # reuse cached digest if HEAD unchanged
trs ingest -o ~/ctx.md          # custom output path (no shadow save)
trs ingest --print              # emit content to stdout instead of path
trs ingest --agent              # agent format ⇒ implicit --print (content to stdout)
trs ingest --warn-at 40k        # stderr warning if digest exceeds N tokens
trs ingest --list               # list saved digests + HEAD sha + stale markers
trs ingest --since HEAD~5       # only files changed since a git ref
trs ingest -l aggressive        # signatures only (full, minimal, aggressive; default minimal)
trs ingest src/ -e tests        # one folder, without paths that contain `tests`
trs ingest --read myproject     # read a saved digest by name
trs ingest --html               # self-contained visual report (see below)
trs ingest --html --max-loc 400 # tune the oversized-file threshold
trs ingest owner/repo           # a remote repo: GitHub shorthand or a git URL
```

**Remote repos:** with [spark](https://github.com/dPeluChe/spark) installed the
clone is kept with your other repos; without it, or with `--tmp`, trs makes a
shallow clone and deletes it on exit. A local folder with that path wins.
It takes `owner/repo`, an `https://` address or `git@host:owner/repo`. An `http://` one
is cloned as you wrote it, so anybody on the way can change what you read. A server that
sends nothing for 30 seconds ends the clone.

**stdout contract:** by default `trs ingest` writes the digest to the store
and prints only the **saved path** (cheap for callers). The agent output
format implies `--print`, so `trs ingest --agent` emits the **digest content**
to stdout directly, no second read step. Passing `-o <file>` always wins:
the content goes to the file and stdout stays the path.

**Partial digests:** a directory or file it could not read does not stop the
digest. It lists them as `failed:` lines on stderr, so stdout stays the path
or the content, marks the digest `<!-- incomplete: ... -->`, and exits 2.
`--fresh` regenerates such a digest instead of reusing it. Binary files and
dangling symlinks are not failures, and neither is anything skipped or
excluded. Text files that are not valid UTF-8 (Latin-1, Windows-1252, …)
are not silently dropped either: they land in the same `failed:` list so
the digest says what it could not read.

**Symbolic links:** a link to a file that is in the digest is one more name for
it (`AGENTS.md & CLAUDE.md`). Any other link is not read: a repo can carry one that
points at a file of whoever digests it, such as an SSH key, or at a file of the
project that `.gitignore` leaves out. Links to outside the project are named on
stderr. This does not change the exit code. Digests made with 0.14.3 or older did
follow them, so make again those of repos you do not trust.

**In-band budget warning (agent mode):** the oversized-digest warning normally
goes to stderr, but agents run with `2>/dev/null`, so it never reaches them.
When `--agent` pulls a large digest with **no `--budget`** set (over the
`--warn-at` threshold), the warning is also written **inside the digest header**
(the one thing the agent always reads), nudging a re-run with `--budget`. Set
a budget, or `--warn-at 0` to silence it.

## What the digest contains

```
# <project name>

> <one-line purpose — manifest description or README first paragraph>

## Structure
  <file tree, gitignore-aware>

## Dependencies
  <from Cargo.toml / package.json / pyproject.toml / go.mod>

## Architecture (module roles)
  <top modules grouped by import-graph role — see below>

## Files (highlights)
  <content of priority files — README, main.rs, etc.>

## Files (signatures)
  <function signatures for files that didn't fit in the budget>
```

Priority is roughly: manifest / README / entry points → business-logic
files → everything else. When the budget is tight, later files drop
to **signatures-only** (function/class/struct names, no bodies) so
the agent still sees the shape of the codebase.

### About line + module roles (the "purpose layer")

Right after the title, the digest states the project's **intent**, the
manifest `description`, or the README's first prose paragraph, so the
reading agent gets *what this is*, not just *what files exist*.

The **Architecture** section classifies the most-connected modules by
pure import-graph topology (fan-in ↓ / fan-out ↑), no AST required:

- **entry**: roots nothing imports (main, CLI).
- **core**: high fan-in, everything routes through them.
- **leaf**: imported by many, import nothing (utils, types).
- **internal**: mid-graph plumbing.

This is the same signal the `--html` report draws as a colored graph,
rendered as a compact list so it costs almost nothing in tokens.

## Budget-aware truncation

`--budget 128k` sets a ~128 000-token target. trs uses a greedy
packing strategy:

1. Manifest + README always fit in full.
2. Entry points (main.rs, index.ts, etc.) fit in full if possible.
3. Remaining files fit in full **or** as signatures, whichever the
   budget allows.
4. If nothing fits at full content, everything degrades to signatures
   so the *map* still exists even at very tight budgets.

Token counts are approximations (~4 bytes per token). Set
`--warn-at <N>` to emit a stderr warning when the digest exceeds
`<N>` tokens, useful in CI where you want a hard ceiling.

## Staleness detection

Digests are saved by default under `~/.trs/ingest/<owner>/<repo>.md`
with a `.json` file next to it that records the HEAD SHA and the time. Subsequent `trs ingest --fresh` invocations check:

- **HEAD unchanged** → reuse cached digest (instant).
- **HEAD changed** → regenerate.
- **Uncommitted changes** → not looked at: with the same HEAD the cached
  digest is reused. Run it without `--fresh`, or add `--force`, to include
  them.

`trs ingest --list` surfaces staleness explicitly:

```
dPeluChe:
  trs @84231d3  (235.3KB, 60.2k tokens, just now)
acme:
  old-client @c9227f2  (41.0KB, 10.5k tokens, 12d ago)  ● 9 commits behind
```

## Scoped ingests

- `--changed`: only uncommitted files (working tree vs HEAD), new ones included. Useful
  for "here's what I'm touching, help me finish it."
- `--since-last`: only files changed since the last ingest of this
  project. Useful for incremental context rollouts on long-running
  sessions.
- `--deps`: dependency graph only, no file contents. Useful as a
  lightweight primer when the full digest would exceed budget.

A `--level`, `--budget` or `--since` it cannot use is an error, and nothing is
written.

## Visual HTML report (`--html`)

`trs ingest --html` swaps the Markdown digest for a **self-contained
HTML report**, a single file with all CSS/JS inlined (no CDN, survives
a strict CSP), light/dark theme aware. It's for humans skimming a repo,
where the Markdown digest is for agents reading one.

```bash
trs ingest --html                    # writes <project>-report.html
trs ingest --html -o report.html     # custom path
trs ingest --html --max-loc 400      # flag files over 400 LOC (default 500)
```

The report renders, from the same ingest data:

- **KPIs**: lines, files, symbols indexed, oversized-file count.
- **File mix**: distribution by extension.
- **Where the code lives**: LOC-by-module bars; click a bar to expand
  its files.
- **How it connects**: an interactive force-directed module graph.
  Circle size = LOC; **color = role** (entry / core / leaf / internal,
  the same purpose layer as the Markdown digest). Hover to preview,
  click a node to pin its links, drag to rearrange.
- **Oversized files**: anything over `--max-loc`, split candidates.
- **Isolated modules**: code folders with **no import edge in or
  out**, unreachable via imports, so likely dead or standalone. This
  is a *module-level* heuristic; it self-suppresses when import
  resolution looks incomplete for the language (>40% flagged), and
  symbol/function-level dead code is deferred to the language's own
  tool (`cargo`, `knip`, `vulture`).
- **Duplicate functions**: near-duplicate function pairs found with
  MinHash + LSH over token shingles (copy-paste candidates to unify).
- **Assets & binaries**: images, media, fonts skipped by the digest
  but real weight in the repo, heaviest first.

## Ollama post-processing

`--ollama <model>` sends the digest to a model running locally
(`localhost:11434`) and keeps its summary instead; `--ollama auto` picks the
first local model.

```bash
trs ingest --ollama llama3.1
```

It adds latency and the summary loses detail: only the first 24,000 characters
of the digest are sent. If Ollama is not running or the model is not there, trs
says so on stderr and writes the normal digest. There is no config setting.

## Storage layout

```
~/.trs/ingest/
├── dPeluChe/
│   ├── trs.md         # digest content
│   └── trs.json       # HEAD sha, time, files, tokens, project root, trs version
└── acme/
    ├── old-client.md
    └── old-client.json
```

Each digest is saved as `<owner>/<repo>`, taken from the `origin` remote. A
project without one uses its parent folder and its own name. Delete files here
to clear the cache; the next `trs ingest` writes them again.

## Reading saved digests

```bash
trs ingest --read                      # the project you are in
trs ingest --read myproject            # by name
trs ingest --read acme/myproject       # when two owners have the same name
trs ingest --read myproject | pbcopy   # copy to clipboard
```

An exact name wins over a longer one that contains it, and part of a saved name
works when it matches only one digest. Otherwise it exits 1 and lists the
matches, or says that there is none.

## Typical workflows

### One-shot context for a new chat session

```bash
trs ingest --budget 64k --print | pbcopy
# paste into Claude / GPT / Gemini
```

### Incremental context during a long session

```bash
trs ingest                   # full digest, once at the start
# ... work happens ...
trs ingest --since-last --print   # only what changed, paste when relevant
```

### CI digest for PR review agents

```bash
trs ingest --changed --budget 32k -o /tmp/pr-context.md --warn-at 20k
# attach /tmp/pr-context.md to the PR review agent invocation
```

## Live example: trs ingesting itself

[`docs/development/codebase-digest.md`](https://github.com/dPeluChe/trs/blob/main/docs/development/codebase-digest.md)
is the output of `trs ingest --budget 128k` run against this repo.
About 240 KB and 60k tokens for some 380 files, a realistic example of
what a digest looks like, and a drop-in context primer for agents
working on the trs codebase itself.

## See also

- [`docs/support/commands.md`](../support/commands.md), `trs ingest`
  in context with other built-in tools.
- [`docs/features/stats.md`](./stats.md): how ingest runs show up in
  the savings dashboard.
