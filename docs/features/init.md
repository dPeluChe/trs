# `trs init`: install hooks for AI agents

`trs init` wires your AI coding agent's shell-execution pipeline through
`trs rewrite` so every command gets compressed automatically. Eighteen
agents are supported end-to-end. See [`docs/development/agent-integrations.md`](../development/agent-integrations.md)
for the full per-agent reference.

## Quick reference

```bash
trs init --show                      # status of all 18 agents
trs init --all --global              # install for every detected agent
trs init <agent>                     # install for one: claude, gemini, cursor, …
trs init --all --global --dry-run    # preview every file that would change
trs init --all --global --force      # refresh templates (see "Refreshing hooks")
trs init <agent> --replace           # migrate cleanly from another compressor
```

## What gets installed where

| Agent | Type | Target |
|---|---|---|
| Claude Code | JSON hook | `~/.claude/settings.json`; per project, `.claude/settings.local.json` |
| Gemini CLI | JSON hook | `~/.gemini/settings.json` |
| Cursor | JSON hook | `~/.cursor/hooks.json` |
| Factory Droid | JSON hook | `~/.factory/settings.json` |
| OpenCode | TS plugin | `~/.config/opencode/plugins/trs.ts` |
| Kilo Code | TS plugin | `~/.config/kilo/plugins/trs.ts` |
| Pi Coding Agent | TS extension | `~/.pi/agent/extensions/trs.ts` |
| Codex | JSON hook (codex-cli ≥ 0.134) + rules fallback | `~/.codex/hooks.json` (PreToolUse) + `~/.codex/AGENTS.md` |
| Antigravity IDE | Rules append (sentinel block) | `~/.gemini/GEMINI.md` |
| Antigravity CLI (`agy`) | Rules append (sentinel block) | `~/.gemini/GEMINI.md` |
| Devin Desktop (ex-Windsurf) | Rules file | `.devin/rules/trs.md` (legacy: `.windsurfrules`); aliases `devin` / `devin-desktop` / `windsurf` / `cascade` |
| Devin CLI | JSON hook | `~/.config/devin/config.json` (`--global`) / `.devin/config.json` (project), merged under `hooks` (matcher `exec`); aliases `devin-cli` / `devin-terminal` / `dcli` |
| VS Code Copilot / Copilot CLI | JSON hook (one file, read by both) | `.github/hooks/trs.json` (project) / `~/.copilot/hooks/trs.json` (`--global`); aliases `vscode` / `vs-code` / `copilot` / `vscode-copilot` / `code` / `copilot-cli` / `gh-copilot` |
| OpenClaw | JS plugin + config enable | `~/.openclaw/plugins/trs/` (`openclaw.plugin.json` + `index.js`) + enable entry in `~/.openclaw/openclaw.json`; aliases `openclaw` / `claw`; global only |
| Hermes | Python plugin + config enable | `~/.hermes/plugins/trs-rewrite/` (`__init__.py` + `plugin.yaml`) + `plugins.enabled` entry in `~/.hermes/config.yaml` (`HERMES_HOME` overrides the home dir); aliases `hermes` / `hermes-agent`; global only |
| Trae | JSON hook (unverified) | `.trae/hooks.json` (project) / `~/.trae/hooks.json` (`--global`) |
| Mistral Vibe | TOML hook (unverified) | `~/.vibe/hooks.toml`; global only |
| Zed (Agent Panel) | Rules append (sentinel block) | `./AGENTS.md` (project only, native agent has no tool hooks, zed#52688; `--global` is a no-op with a note); aliases `zed` / `zed-ide` |

Hooks fire deterministically on every shell-tool invocation. Rules
files are probabilistic: they only work because the agent chooses to
follow the guidance in them.

Zed attribution note: the native Zed agent is rules-only, so its runs
show as `(untagged)` in `trs stats --by-agent`. External agents run
inside Zed via ACP (Claude Code, Codex CLI, Gemini CLI, OpenCode) are
the real CLIs, their own trs hooks fire transitively and runs are
attributed to the backend agent's label, not Zed.

Codex needs **codex-cli ≥ 0.134**, the first release that applies the
`PreToolUse` hook's `hookSpecificOutput.updatedInput.command`. `trs init
codex --global` merges a `PreToolUse` hook into `~/.codex/hooks.json`;
approve it once via Codex's `/hooks` prompt and commands get rewritten
automatically, no `trs` prefix needed. Until the hook is trusted, the
`~/.codex/AGENTS.md` block tells the model to prefix shell commands with
`trs`. Older codex builds reject the hook ("unsupported updatedInput"):
upgrade codex-cli. `codex exec` (non-interactive) runs
the hook too, once it is trusted.

## Preview with `--dry-run`

`--dry-run` lists every file that would change without writing
anything. Useful before installing globally on a machine that already
has other tooling in those configs.

```bash
trs init --all --global --dry-run
trs init codex --global --dry-run
```

Each line shows the target path and the planned action (`would
create`, `would merge trs hook entries into`, `already configured`).
Re-run without `--dry-run` to apply.

## Collision handling

Before writing, `trs init` scans the target config for hooks installed
by another shell-compression tool. Two competitors are detected today:

- **rtk** (Rust Token Killer): `rtk rewrite`, `rtk proxy`, `rtk git`
- **token-optimizer**: `token-optimizer`, `tokopt`

The scan follows `@imports` inside Claude/Gemini CLAUDE.md /
GEMINI.md up to depth 3, so a competitor installed via
`@RTK.md` gets detected too. It runs symmetrically over home and
project paths regardless of the `--global` flag.

Why this matters: when two compressors both fire on the same command,
the second one parses the first one's compressed output. The results
range from inaccurate token counts to garbled context the agent can't
read. The hook layer reports success either way, so failures are
silent.

Default behaviour on detection: **abort** with a report of every
location flagged and the options below.

### `--replace` (recommended for migrations)

Scrubs the competitor's hook entries from each JSON file we detected,
then installs trs. Rules-file collisions (e.g. a `CLAUDE.md` that
describes rtk in prose) are flagged but not edited, rewriting
someone's markdown is out of scope.

```bash
trs init claude --replace
trs init --all --global --replace
```

### `--force` (not recommended)

Installs trs alongside the competitor. Both hooks stay active. Only
useful if you have a specific reason to double up temporarily (e.g.
shadow-testing). Documented risk: double-compression can corrupt
command output.

### The abort message

```
Found 1 potential collision(s) while preparing Claude Code install:

  ! /Users/you/.claude/RTK.md, references 'RTK - Rust Token Killer'
    file references another compressor (RTK - Rust Token Killer)

Risk: running two shell-compression tools on the same
command can double-compress and corrupt output.

Recommended: migrate to trs.
  trs init <tool> --replace   remove competitor hooks, install trs   [recommended]
  trs init <tool> --force     install alongside                      [risky]
  abort                       (default) fix the collisions manually
```

## Refreshing hooks

Templates evolve between trs releases. When `trs init --all` reports
`N already configured, 0 installed`, your hooks are written with an
older template, fine in most cases, but you might be missing
improvements (e.g. a widened matcher, a richer rules file, a new
agent the template now supports).

Re-run with `--force` to overwrite with the current template. The
JSON merge preserves any user-added hooks on the same event (lint
runners, analytics, notify scripts); only trs's own entries are
replaced.

```bash
trs init --all --global --force
```

A config that trs cannot read (no permission, or not UTF-8, such as the UTF-16
that `>` writes in Windows PowerShell 5) stays as it is. Its row says
`error: Cannot read …`, the other agents go on, and the command ends with 1.

## `--global` vs project-local

`--global` writes to the agent's home-dir config (`~/.claude/`,
`~/.gemini/`, …). Project-local installs (no flag) write to the
current working directory (`.gemini/settings.json`, etc.). For Claude Code and
Gemini CLI both also write `trs.md`, the output-saver rules, in the home config.

Most users want `--global`: it works across every project. Project-
local is useful for repos where you want trs's behavior isolated to
that checkout, or for CI that needs a pinned local config.

## Bypassing the hook for one command

Sometimes you want the agent to get raw command output: to diff
exact bytes, pipe into `sha256sum`, or assert on an unmodified shell
response. Three equivalent env-var prefixes signal bypass:

```bash
TRS_SKIP=1 git log --pretty=format:'%H %s'
TRS_DISABLE=1 npx tsc --noEmit
env TRS_DISABLE=1 cargo test -- --nocapture
```

`TRS_DISABLE=1` is an alias for `TRS_SKIP=1`, historically users
invented the convention and it's now recognized. The env-wrapped form
(`env TRS_DISABLE=1 <cmd>` or `/usr/bin/env TRS_SKIP=1 <cmd>`) is
also stripped so the bypass survives the `env` indirection.

The env-var assignment stays in the command string; the shell strips
it before executing the downstream program, so the bypass is
transparent to git / cargo / whatever. Any value after `=` works, 
we only check for the prefix.

No global toggle: the bypass is always per-invocation. Removing trs
entirely is done via uninstall (below), not via an always-skip flag.

## Agent attribution (`TRS_AGENT`)

When `trs rewrite` or a plugin template rewrites a command, it
prefixes the result with `TRS_AGENT=<label>` so the downstream
`trs <cmd>` execution can record which agent triggered the run.

The shell strips the env-var assignment before executing git / cargo
/ etc. (so the tagging is transparent to downstream programs) and
trs's tracker picks up the label and writes it into
`~/.trs/history.jsonl`. Run `trs stats --by-agent` to see the
breakdown.

Labels per agent:

- `claude`: Claude Code
- `droid`: Factory Droid (the hook command carries `--caller droid`;
  pre-v0.6.16 installs shared Claude's label, re-run `trs init droid`)
- `gemini`: Gemini CLI
- `antigravity`: Antigravity IDE / CLI (`agy`): rules-only (no hook),
  but direct `trs <cmd>` runs inside agy are attributed via the
  `ANTIGRAVITY_CONVERSATION_ID` env var agy exports. See
  [research notes](../development/antigravity-hooks-research.md).
- `cursor`: Cursor
- `opencode`: OpenCode (baked into the plugin template)
- `kilo`: Kilo Code (baked into its plugin template)
- `pi`: Pi Coding Agent (set via `TRS_AGENT=pi` in the extension's
  `spawnHook` env)
- `codex`: Codex when the `PreToolUse` hook is active (codex-cli
  ≥ 0.134); the hook command carries `--caller codex`. Commands the
  model prefixes itself, before the hook is trusted, are `(untagged)`.
- `vscode`: VS Code Copilot via the agent hooks (preview); the hook
  command carries `--caller vscode`.
- `copilot-cli`: GitHub Copilot CLI, which loads the same hook file and
  marks its hook processes with `COPILOT_CLI=1`; trs uses that to tell it
  apart from VS Code. (Runs that arrive through
  VS Code's "Chat: Use Claude Hooks" setting instead show as `claude`.)
- `openclaw`: OpenClaw (set via `TRS_AGENT=openclaw` from the
  plugin's `resolve_exec_env` hook)
- `hermes`: Hermes / hermes-agent (set via `TRS_AGENT=hermes` exported
  by the Python plugin)
- `(untagged)`: rules-only agents (Devin Desktop, Codex fallback) and
  direct-shell invocations, where no programmatic signal is available

If you want to spoof attribution for a specific command (e.g.
testing), prefix manually:

```bash
TRS_AGENT=claude trs git status
```

`TRS_AGENT` is only read by trs: it has no other effect on the
environment.

## Repeated output (Claude Code)

An agent often runs the same command twice and gets the same bytes back:
`git status` while waiting, a build that has nothing new to say. The first copy is still in the conversation, and every later
turn re-reads both. In Claude Code, the hook knows which session (and
which subagent) a command runs in, so it adds `TRS_CTX=<session>` next to
`TRS_AGENT`:

```bash
TRS_AGENT=claude TRS_CTX=6f1c...-a2 trs git status
```

When the output (stdout, stderr and exit code, same command, same
directory, 512 bytes or more) is identical to one already shown in that
context, trs prints one line instead:

```
[trs] unchanged: same output as 4 min ago, still earlier in this conversation; full text: ~/.trs/tee/…
```

- **Only identical output.** One changed byte prints the whole output, as
  always. A failure keeps its `[trs] exit N` line.
- **Per context.** A subagent never saw its parent's outputs, so it has
  its own records. A compaction drops what the session saw: the hook reads
  the transcript lines added since its last call (the subagent's own
  transcript too) and starts over when it finds one. Records older than two days are deleted
  (`~/.trs/seen/`).
- **File reads run as written.** `cat`, `head`, `sed`, `nl` and `awk` are
  not wrapped. trs would hand the bytes back unchanged anyway, and a whole
  output that repeats inside one conversation is about 0.01% of shell output.
  The hook only notes which file was read, for
  [`trs stats --reads`](stats.md#--reads-which-files-agents-open).
- **Other agents** get no tag: they do not tell the hook which session or
  subagent a command belongs to, nor when the context was compacted.
- **Rewind is not seen.** `/rewind` drops later messages without a marker
  trs can tell apart from ordinary parallel tool calls in the transcript.
  An output first shown in a rewound turn can come back as the marker; its
  full-text path is one read away.

The `trs.md` instructions explain the marker and ask the agent to read a
file once and, after an edit, only the lines around the change.

## Uninstalling

Use [`trs uninstall`](uninstall.md). It's symmetric to `trs init`, 
interactive by default, or `--all` / `--tool <x>` / `--output-saver` /
`--dry-run` for scripted removal. JSON hooks get scrubbed (user-added
entries on the same event survive), including the Codex `PreToolUse`
entry in `~/.codex/hooks.json`, plugin files are deleted, and the
Codex sentinel block in `AGENTS.md` is removed in place. See the
`trs uninstall` doc for the per-surface details.

## See also

- [`trs uninstall`](uninstall.md): symmetric removal command.
- [`trs output-saver`](output-saver.md): the symmetric feature for
  LLM-generated output.
- [`trs doctor`](doctor.md): health check that reports install
  coverage.
- [`docs/development/agent-integrations.md`](../development/agent-integrations.md): deep per-
  agent reference (wire formats, protocol quirks, test prompts).
