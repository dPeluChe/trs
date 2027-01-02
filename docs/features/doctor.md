# `trs doctor`: installation health check

`trs doctor` runs a set of checks that cover every surface where a trs
install can go wrong: the binary, the PATH, dependencies, the config
dir, the history file, the hook pipeline, agent integrations, and
agent-doc budgets. Use it after a fresh install, when an agent hook
suddenly stops firing, or when debugging CI.

## Quick reference

```bash
trs doctor          # human-readable report
trs doctor --json   # machine-readable; exits non-zero on any Fail
trs doctor --context            # MCP servers and skills you never use, and long pauses
trs doctor --context --days 30  # look further back (default 14)
```

## What each check does

| Check | What it verifies |
|---|---|
| `trs binary` | Reports version + binary path (never fails, always informational). |
| `trs in PATH` | Every `trs` in PATH. Warns if multiple binaries exist so a shadowed install doesn't silently win. |
| `git available` | `git --version`. Required, several parsers assume git is present. |
| `ripgrep available` | `rg --version`. Optional: `trs search` has its own engine, `rg` is only for running it yourself. |
| `config directory` | `~/.trs/` exists and no other user can open it. Creates it if missing. |
| `history writable` | `~/.trs/history.jsonl` can be written. Reports current size. |
| `stdin pipeline functional` | Pipes `"doctor probe\n"` through `trs clean` and confirms roundtrip. Catches PATH vs executable-bit issues. |
| `AI tool hooks` | Count of detected agents with trs hooks installed (see [`trs init`](init.md)). |
| `codex hook` | Shown only when Codex has the trs rules but no `trs rewrite` hook, so it depends on the agent typing `trs`. |
| `devin-cli hook` | Shown as skipped when the Devin CLI is not installed. Warns when it is and the `trs rewrite` hook is missing. |
| `output saver` | Count of agents with the output-saver block installed (see [`trs output-saver`](output-saver.md)). Warns if zero. |
| `rules blocks` | the rules sections trs splices into `~/.codex/AGENTS.md` and `~/.gemini/GEMINI.md`: current, written by an older trs, duplicated, or from before the sentinels |
| `agent docs` | Scans CLAUDE.md / AGENTS.md / rules files in cwd and reports total token budget. Warns if any single file exceeds ~5k tokens. |
| sandbox and plugins | One line per agent that has them: whether the Grok Build app and Codex sandboxes can write the trs history, and whether the OpenCode, Kilo, Pi, OpenClaw and Hermes plugins are the current ones. |
| `session context` | How many MCP servers and skills Claude Code carries in this project, with an estimate of their tokens. Shown only where Claude Code has run; see [below](#what-claude-code-carries---context). |

## Reading the report

```
  TRS Doctor: Installation Health Check

  ✓ trs binary
      version: 0.14.3
      path:    /Users/you/.local/bin/trs
  ✓ trs in PATH
      path: /Users/you/.local/bin/trs
  ✓ git available
      version: git version 2.52.0
  ✓ ripgrep available
      version: ripgrep 15.1.0
  ✓ config directory
      /Users/you/.trs
  ✓ history writable
      size: 586.5K tracked
  ✓ stdin pipeline functional
  ✓ AI tool hooks (3/18 configured)
      Claude Code, Gemini CLI, OpenCode
  ✓ Devin CLI not detected, skipped
  ~ output-saver not installed
      → `trs output-saver --install` adds the rules block to agent configs
  ✓ rules blocks: none installed
  ✓ 2 files, 1.8k tokens loaded per agent session
      → run `trs audit-docs` to review duplicates / dead refs / embedded bloat
  ✓ opencode plugin is current

  ───────────────────────────────────
  12 passed   0 failed   1 warnings
```

Markers:

- `✓` pass: the check succeeded.
- `~` warn: something worth attention, but not blocking. Reported
  with a hint about how to act.
- `✗` fail: something broken. Exits non-zero in JSON mode so CI
  catches it.

## What Claude Code carries: `--context`

Every MCP server and skill adds its names and descriptions to the context, and
Claude Code sends that again with each request, used or not. `trs doctor
--context` lists them for the current project, beside how much you used them:

```
  MCP servers and skills: ~13.0k tokens, read again with every request.

  MCP servers       tools   tokens  calls in 14 days, all projects
  tasky                96     ~747  19
  docs-search          14     ~558  none

  Skills: 80 listed, ~6.2k tokens
  Not used in 14 days: 69, ~4.2k tokens. Biggest first:
    seo-review, changelog, ...

  Long pauses: 155 times a session went on after more than an hour, and its whole
  context was written again: ~4.8% of the cost of 14 days.
```

- **Where it comes from.** The lists are the ones Claude Code recorded in the
  newest session of this project since its last compaction. Calls and pauses
  come from every transcript in `~/.claude/projects` changed in those days. It
  only reads, and nothing leaves your machine.
- **Tokens are estimates**, from the text of each list. The share of the cost
  uses the price ratios in
  [context-cost-research.md](../development/context-cost-research.md).
- **What to do.** In Claude Code, `/mcp` turns a server off for one project and
  keeps its setup, and `/skills` hides a skill. `/skill-doctor` has the cost of
  each skill. trs changes none of it.
- **Expect a small saving.** On the machine this was measured on, everything
  unused was about 1% of the cost; long pauses were 5%. Claude Code caps the
  skill list at 1% of the context window, so if yours is over the cap, hiding a
  few skills only makes room for the descriptions of others.
- Claude Code only: the other agents do not record what they load.

`trs doctor --context --json` gives the same as data, with every unused skill.

## JSON mode

```bash
trs doctor --json
```

Returns a structured report suitable for piping into other tools.
Exits with status 1 if any check failed. Useful in provisioning
scripts:

```bash
if ! trs doctor --json > /dev/null; then
  echo "trs install is broken"
  exit 1
fi
```

## Typical fixes

- **`trs not found in PATH`**: The binary isn't reachable from this
  shell. Re-run the installer, or add `~/.local/bin` to `PATH`
  explicitly. See [`trs upgrade`](upgrade.md) for a one-command
  refresh.
- **Multiple `trs` binaries in PATH**: You have both the curl install
  and an npm or cargo install on the box. Uninstall the duplicates
  so the first one wins deterministically.
- **`stdin pipeline failed`**: The binary's executable bit was
  stripped (sometimes happens after file-sync tools). Re-install.
- **`no AI tool hooks installed`**: Run `trs init --all --global`.
- **`output-saver not installed`**: Run `trs output-saver --install`
  (check-first, it won't write without confirmation).
- **`agent docs oversized`**: Run `trs audit-docs` to find the
  biggest offenders.

## See also

- [`trs init`](init.md): install the input-side hooks that `doctor`
  reports on.
- [`trs output-saver`](output-saver.md): install the output-side
  rules block that `doctor` reports on.
- [`trs audit-docs`](audit-docs.md): the tool that fixes the
  oversized-docs warning.
- [`trs upgrade`](upgrade.md): re-run the install pipeline.

### What `rules blocks` is for

`output saver` already answered "is that block current?" for one of the two
things trs writes. This is the other half. A rules block installs once and
then freezes unless something checks it, and a frozen block is worse than no
block: a text fix ships and reaches nobody, and the stale copy can end up
contradicting the block beside it in the same file.

Four states, three of them actionable:

- **current**: matches the template this binary ships.
- **written by an older trs**: `trs init --all --global` refreshes it.
- **duplicated**: two marker pairs in one file. trs refuses to splice across
  them rather than risk deleting what sits between, so this one needs you to
  open the file and remove the older block.
- **pre-sentinel**: prose from before the markers existed. Its end cannot be
  located reliably, same conclusion.

