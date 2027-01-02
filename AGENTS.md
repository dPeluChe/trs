# AGENTS.md: trs (Token-Reducing Shell)

## What is trs

A Rust CLI that transforms noisy terminal output into compact, structured signal.
Cuts up to 60% of the tokens AI agents spend on terminal output, measured on real sessions (see docs/development/benchmarks/).

## Pre-generated codebase digest

[`docs/development/codebase-digest.md`](./docs/development/codebase-digest.md)
is a snapshot of the entire trs codebase produced by `trs ingest`.
Drop it into any agent's context for an instant map of the project
without having to run `trs ingest` yourself.

The digest can drift from HEAD between releases. Regenerate before
tagging a release, or whenever `src/` has moved meaningfully.

Run `./scripts/sync-codebase-digest.sh`. It uses the trs that has the version
in `Cargo.toml`: the one in `target/`, or else the one in `PATH`.

## Scripts

Reusable tools live in `scripts/` (see [`scripts/README.md`](./scripts/README.md)); extend one
before writing a new script.

In a git worktree, put `scripts/with-target.sh` before what builds or tests
(`scripts/with-target.sh cargo test --test cli_trim`, `scripts/with-target.sh repokit gate`),
and in the main checkout too while there are worktrees. They share the `target/` of the main
checkout, where plain `cargo` could run the tests that a worktree built. The pre-push hook
already uses it, but the checks of repokit run before that hook: `scripts/with-target.sh git push`
covers both.

A push runs every check, so before it `repokit gate --rules` (one second) is enough; the whole
`repokit gate` runs the suite one more time.

## Related commands worth knowing

- `trs stats`: cumulative savings across commands (shows date range, today
  vs. average, last command, top-reducers).
- `trs doctor`: installation health check. Warns when AGENTS.md / CLAUDE.md
  exceed ~5k tokens and points at `trs audit-docs`.
- `trs audit-docs`: static analysis of agent instruction files
  (CLAUDE.md, AGENTS.md, rules files). Surfaces cross-file duplicates,
  embedded code/SQL/JSON blocks that belong elsewhere, dead `@imports`,
  and (for code fences) cross-references declared symbols against
  the actual source tree (so you can REMOVE ones already defined in src/
  and EXTRACT ones that don't live anywhere yet).
- `trs output-saver`: install a short output-reduction rules block
  into each agent's global config (AGENTS.md / CLAUDE.md / Cursor rules).
  Closes the symmetric gap: trs compresses what agents SEE via
  `trs rewrite`; output-saver asks for concise replies, no invented paths or
  APIs, and short code comments. Tests found reply rules save little:
  `docs/development/output-cost-findings.md`.
  Check-first by default (`--install` to commit, `--remove` to undo).
- `trs ingest`: project digest for LLM consumption. Use symbol index,
  compression levels, or `owner/repo` URL shorthand.
- `trs init --show`: see which AI agents have trs hooks installed.
- `trs upgrade`: detects the install channel (npm / curl) and re-runs
  it for the latest release. `--check` dry-runs, `-y` skips the
  confirmation prompt. See [`docs/features/upgrade.md`](./docs/features/upgrade.md).
- `trs init <tool>`: now runs a collision pre-check: detects hooks
  from other token-compression tools (via `@imports` too) and aborts
  by default. `--replace` removes competitor hooks cleanly, `--force`
  installs alongside (risky, double-compression can corrupt output).
  See [`docs/support/other-token-savers.md`](./docs/support/other-token-savers.md)
  for the list of tools we coexist with.
- `trs stats --by-agent`: breakdown by which AI agent fired each
  rewrite. Reads the `TRS_AGENT` env var that `trs rewrite` and
  plugin templates inject into the command line. Rules-only agents
  and direct shell runs show as `(untagged)`.
- **TRS_SKIP=1 prefix**: per-invocation bypass. Agents (or users)
  that need raw output for a specific command can prefix
  `TRS_SKIP=1 <cmd>`; `trs rewrite` passes it through unchanged.

## Architecture

End-to-end design, module map by responsibility and decisions:
[`docs/ARCHITECTURE.md`](./docs/ARCHITECTURE.md). Code rules (500-line files,
tests, error handling, commits): [`docs/CONVENTIONS.md`](./docs/CONVENTIONS.md).

`src/` is about 300 files. Rather than mirror the tree here (it drifts the
moment anything moves), generate it on demand. trs does this itself:

    trs ingest --print          # structure + module roles + symbols
    trs ingest --html           # same, as a visual report

The load-bearing entry points:

| Path | Role |
|---|---|
| `main*.rs` / `cli.rs` / `commands*.rs` | entry, flag precedence, command enums |
| `classifier*.rs` | command -> parser routing, subprocess execution |
| `rewrite*.rs` | the hook: decides what gets wrapped with `trs` |
| `router/handlers/` | one parser per command family |
| `ingest/` | project digest + `--html` report |
| `output_saver*.rs` | the rules block installed into agent configs |
| `schema/` | `search` / `replace` JSON output types |

## Key Design Decisions

- **Auto-detect**: `trs git status` detects "git" + "status" and routes to git-status parser
- **Flags anywhere**: `trs git status --json` and `trs --json git status` both work. After the command, a flag the program itself takes goes to the program (`trs python3 x.py --json`, `trs gh run list --json id`)
- **Pipe support**: `git status | trs parse git-status` also works
- **No runtime deps**: Single binary, ~7MB, works on macOS/Linux/Windows
- **Modular by design**: one job per file, 500 lines at most (`tests/file_size.rs`).
- **Token tracking**: Every execution logged to ~/.trs/history.jsonl
- **3-tier fallback**: parser OK → raw output → truncated passthrough with `[trs:passthrough]`
- **Generic fallback**: commands without a parser get whitespace/ANSI cleanup, which saves little (2-16% measured).
  One class is exempt: commands whose output is a re-layout of their input
  (`awk`, `cut`, `column`, `xxd`, `iconv`, `jq`, …) are handed back byte for
  byte, because the runs of spaces and blank lines that the reducer collapses
  are their payload. See [`docs/support/safety.md`](./docs/support/safety.md).
- **Config system**: `~/.trs/config.toml` for tunable limits
- **Agent integrations**: 18 agents supported across 3 integration types
  (hook / plugin / rules). Wire-format differs per hook agent
  (Claude/Gemini/Cursor), see [`docs/development/agent-integrations.md`](./docs/development/agent-integrations.md)
  for per-agent mechanism, quirks, and test prompts.

## Development

- `cargo build`: build; `cargo install --path .`: install globally.
- `cargo test --no-fail-fast`: full suite (one failing suite shouldn't
  mask the rest).
- `./docs/development/benchmarks/benchmark.sh`: compare against other
  token-savers; see
  [`docs/development/benchmarks/README.md`](./docs/development/benchmarks/README.md).

The exact lint/build/test commands the ship gate uses live in
[`.repokit.yml`](./.repokit.yml).

## Testing

- Unit tests live beside the code in `src/`; integration tests in `tests/`.
- 800+ CLI integration tests (`tests/cli_*.rs`, about 90 files)
- 600+ other integration tests (about 50 files)
- Run `cargo test --no-fail-fast` for the current totals. CI gates on ubuntu, macOS and Windows with zero warnings.
