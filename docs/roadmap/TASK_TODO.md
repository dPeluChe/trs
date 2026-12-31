# trs: Roadmap

Binary: `trs` | Language: Rust | Next: **1.0**

Only open work lives here. What was finished or turned down, with the reason, is in
[`completed/`](./completed/): look there before you propose something again.

## Before 1.0

- [ ] **Total cost with and without trs.** The same tasks with the rewrite on and off: input, output, turns, cost and
      correct answers. trs cuts what goes in; one report elsewhere saw the model write 50% more after it. Write down the
      tasks and the pass mark first, then run. Start from `docs/development/benchmarks/transcript_output.py`.
- [ ] **Replay real commands** (Claude Code transcripts, `~/.trs` history) through `trs rewrite`: list what the lock
      rejects, and wrapped programs that are not on `PATH` (shell functions, aliases).
- [ ] **Say which agents are checked live.** Written and tested on files only: Hermes, OpenClaw, Mistral Vibe, Trae,
      Kiro, Devin CLI (`updatedInput`), the Cursor output-saver plugin. Try each one, or say so in
      `docs/support/agents.md`. For Hermes, check first that a change made in place to `args` has any effect.
- [ ] **Agree on what 1.0 promises to keep**: subcommands, `--json` shapes, the config file, the history format.

## Waiting for something we do not have

- [ ] **A Windows machine**: Claude Code's PowerShell tool gets no hook (the matcher is only `Bash`), `install.ps1` has
      no fallback when the download redirect fails, and nobody has checked the name Claude Code gives a project folder
      there (`trs discover`, `trs doctor --context`).
- [ ] **The Grok Build app and CLI 2.x** on the owner's Mac (Cursor was renamed on 30 Nov 2026): that `Cursor.app` is
      still found under its new name, that `~/.cursor/hooks.json` still fires, and what `trs init cursor` should
      install for a CLI that reads `~/.grok`. Then try the Grok input hook again: on 1.0.70 it bypassed deny rules
      ([agent-integrations.md](../development/agent-integrations.md)).
- [ ] **An API key**: count the benchmark outputs with the provider's `count_tokens`, fit characters per token for JSON,
      logs, code, diffs and prose, and use that in `trs stats` instead of bytes/4. Never at run time: trs stays offline.

## Small, any time

- [ ] A test that every agent of `trs init` has a row in `README.md`, `README.es.md` and `docs/support/agents.md`.
- [ ] End-to-end tests for the last lines of `trs init`: `--all`, one tool, `--dry-run`, an unknown tool.
- [ ] Failure cases for `xcodebuild` and Gradle in `tests/quality_harness.rs`.
- [ ] `ls -l /dev --time-style=long-iso`: a device's `major, minor` still moves the ISO date one column.

## Measure first, build only if it pays

- [ ] **`ps` with chosen columns** (`ps -axo pid,etime,command`): only the default layouts of `ps aux` and `ps -ef` are
      summarized; the rest is printed whole. Few calls, but the largest outputs seen with no cut at all. Keep every
      column asked for, shorten very long command lines, cap the rows and save the full list. Measure first what reaches
      the model: the agent cuts output this long by itself.
- [ ] **Count every command the hook sees**, also the ones it leaves alone (`grep`, `find` and `rg` in Claude Code), as
      daily counts and never the command text. Without it `trs stats --by-category` shows a low `search` for Claude Code.
      Decide after using `--by-category` and `--reads` for some days.
- [ ] **Repeated paths**: one heading per file in `trs search` and compiler errors, like `rg --heading`.
- [ ] **Uniform JSON arrays** as a table with one header in `trs json` and `trs read`. Never in `--json`.
- [ ] **Dates and numbers without loss**: a date repeated on every line said once. Done for `ls -l` (#395); logs and
      `gh` lists are left. Never round or make it relative.
- [ ] **The output saver in long sessions** (more than 30 turns) and on a weaker model, the two cases not tested
      ([output-cost-findings.md](../development/output-cost-findings.md)).

## After 1.0, with a real case behind it

- Compress the output of the agent's own tools (Read, Grep, Web) where the agent allows it.
- An MCP server for desktop chat apps, which run no shell. Is it worth the setup it asks of the user?
- ACP (Agent Client Protocol): can trs sit in the terminal path the editor controls?
- Antigravity CLI: use its own `hooks.json` (1.4.12 and later) instead of the rules file.
- Hooks for Aider, Goose, Amp, Crush, Continue.dev and Cody.
- `trs ingest`: leave secrets out of a digest, `--grep` over saved digests, compare a full and a compact digest.
- Limits per command in the config (`[commands.cargo-test] max_failures = 20`).
- `trs audit-docs`: say where to split a section, and find what `CLAUDE.md` repeats from `README.md`.
- Shell completions, a Homebrew tap, `trs stats --graph`, parsers for `next build` and `prisma generate`.
