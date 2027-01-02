# `trs uninstall`: remove trs from agent configs

`trs uninstall` is the inverse of [`trs init`](init.md). It walks every
surface `trs init` (and `trs output-saver`) wrote to and cleans up:
JSON hook entries, plugin files, sentinel-delimited rules blocks, and
the output-saver sidecar / `@import` line.

## Quick reference

```bash
trs uninstall                        # interactive, lists installed agents
trs uninstall <agent>                # one agent (claude, codex, gemini, …)
trs uninstall --all                  # every agent, with confirmation
trs uninstall --all --yes            # no prompt, for scripts / CI
trs uninstall --output-saver         # only the output-saver, of every agent
trs uninstall codex --output-saver   # only the output-saver, of one agent
trs uninstall --dry-run              # preview without writing
```

## What gets removed per surface

| Surface | Action |
|---|---|
| JSON hooks (Claude / Gemini / Grok Build app / Factory Droid / Devin CLI / Copilot / Trae) | scrub entries whose `command` contains `trs rewrite` |
| Plugin files (OpenCode / Kilo / Pi / OpenClaw / Hermes) | delete the trs plugin or extension file |
| Mistral Vibe `hooks.toml` | remove the sentinel-delimited block |
| Codex AGENTS.md | remove the sentinel-delimited block; delete the file if it was just our block |
| Codex `hooks.json` | scrub the `trs rewrite` `PreToolUse` entry from `~/.codex/hooks.json` (preserving the user's other hooks). On codex-cli ≥ 0.134 this is a real, valid hook; on older builds it's an inert orphan, either way it's removed cleanly |
| Devin Desktop rules file (id `devin`, ex-Windsurf) | delete `.devin/rules/trs.md`; in the legacy `.windsurfrules`, remove only the trs rules, and delete the file if nothing else is left |
| Antigravity rules block | remove the `<!-- trs:antigravity-rules:start v1 -->` … `:end -->` block from `~/.gemini/GEMINI.md` (v0.6.6+ rules-only integration) |
| Output-saver block (Imported agents) | remove the sidecar `trs.md` and the `@trs.md` import line |
| Output-saver block (inline agents) | remove the `<!-- trs:output-saver:start v1 -->` … `:end -->` block in place |
| Output-saver file of its own (Grok Build app, Copilot, Kiro) | delete the trs file or plugin |

`--all`, and `--output-saver` with no agent, cover every agent that has the output-saver, also
the ones `trs init` does not know (Grok Build CLI, Kiro). `trs uninstall
antigravity` leaves `~/.gemini/trs.md` in place, because Gemini CLI uses the
same file.

Exit 1 means that something trs wrote is still there: a `!` line says what and
why. An agent trs does not know is exit 2, with the list of names.

## Interactive mode

Run `trs uninstall` with no arguments. It scans both global
(`~/.tool/`) and project-local (`./.tool/`) paths and lists only the
agents with trs artifacts present:

```
trs uninstall: interactive

Installed:
  [1] Claude Code          hooks → ~/.claude/settings.json
  [2] Gemini CLI           hooks → ~/.gemini/settings.json
  [3] OpenCode             plugin → .opencode/plugins/trs.ts
  [s] output-saver blocks only (preserve hooks)
  [a] all of the above
  [q] quit

Pick (e.g. 1,3 or 'a'):
```

Type a comma-separated list of indices, `a` for everything,
`s` for output-saver only, or `q` to abort.

## `--dry-run`

Lists every file that would change and the action taken (`would scrub`,
`would delete`, `would remove trs block from`) without touching the
filesystem. Useful when uninstalling on a machine you can't easily
restore.

```bash
$ trs uninstall --all --dry-run --yes
trs would remove from Claude Code:
  - would scrub 1 trs entry/entries from /Users/you/.claude/settings.json
  - would remove output-saver block (claude)
trs would remove from Codex:
  - would remove trs block from /Users/you/.codex/AGENTS.md
note: dry-run: nothing was written. Re-run without --dry-run to apply.
```

## Preserving user-added hooks

The JSON scrub is scoped to entries whose `command` field references
`trs rewrite`. User-added hooks on the same event (e.g. a `notify.sh`
on `SessionStart`, lint runners, analytics) survive untouched. If your
`~/.claude/settings.json` contained:

```json
{
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [{ "type": "command", "command": "trs rewrite" }] },
      { "matcher": "*", "hooks": [{ "type": "command", "command": "notify.sh" }] }
    ]
  }
}
```

`trs uninstall claude` leaves only the `notify.sh` entry behind.

## Sentinel-based detection

For Codex's `AGENTS.md` and the inline output-saver block,
`trs uninstall` keys on the start sentinel `<!-- trs:codex-rules:start
v1 -->` / `<!-- trs:output-saver:start v1 -->` (see
`docs/features/init.md` and `docs/features/output-saver.md` for the
exact markers). If you've moved the block somewhere unusual but the
sentinels are intact, uninstall still finds it.

## What `trs uninstall` does NOT do

- **Doesn't uninstall the trs binary.** Drop the binary yourself
  (`rm ~/.local/bin/trs`) or use your package manager.
- **Doesn't touch `~/.trs/`** (history, config, tee logs). Delete it
  manually if you also want to drop telemetry.
- **Doesn't undo `TRS_AGENT=` / `TRS_SKIP=` env vars** baked into shell
  configs. Search your `.zshrc` / `.bashrc` if you added them.

## See also

- [`trs init`](init.md): install hooks for AI agents.
- [`trs output-saver`](output-saver.md): the symmetric feature for
  LLM-generated output (its `--remove` is bundled into
  `trs uninstall --output-saver`).
- [`trs doctor`](doctor.md): health check; reports install coverage.
