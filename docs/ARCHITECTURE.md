# Architecture

How trs works from `main` to the bytes it prints. This is the map of
responsibilities and the reasons behind them. It does not list files: the tree
drifts, so generate it with `trs ingest --print` (or read
[`development/codebase-digest.md`](development/codebase-digest.md)). Code
style rules live in [`CONVENTIONS.md`](CONVENTIONS.md).

trs is one Rust binary with no runtime dependencies. It sits in two places:

- **Output side** (`trs <cmd>`): runs a command, shrinks what it printed.
- **Input side** (`trs rewrite`): a hook that puts `trs` in front of the
  commands an AI agent is about to run, so the output side fires on its own.

## End to end

```
agent tool call            hook (trs rewrite)          trs <cmd>
"git status" ───────────▶ gate + guard + wrap ──────▶ spawn child, capture
                                                       │
agent sees ◀── tee pointer ◀── 3-tier pick ◀── parser ◀┘
                  history.jsonl ◀── tracker (redacted)
```

## Entry point and CLI

`main` (src/main.rs) does four things before any command logic:

1. Installs a panic hook that turns a closed-pipe panic (`trs ... | head`)
   into a quiet exit 141.
2. Runs the real work on a thread with a 16 MB stack, because the default
   Windows main-thread stack overflowed on large test output (issue #58).
3. Takes the **external fast path**: if the first argument is not a trs
   subcommand and not a flag, clap is skipped entirely and the arguments go
   straight to `run_external` (`main_args::is_external_fast_path`). The
   subcommand list there is pinned to the clap definition by a test, because
   a name missing from it silently becomes an external command.
4. If any argument is not valid UTF-8, `run_unparsed` runs the command as
   typed without trs reading it.

Everything else goes through clap (`cli.rs` for global flags, `commands*.rs`
for the subcommand enums) and `Router` dispatches to a handler.

### Flag precedence

Global flags (`--raw --compact --json --csv --tsv --agent --stats`) are
accepted anywhere, so `trs --json git status` and `trs git status --json`
are the same. After the command, a flag the program itself takes is the
program's (`classifier_args::child_owns_format_flag`). When several format flags are given the winner is fixed:
`json > csv > tsv > agent > compact > raw`, default compact
(`OutputFormat::output_format` in src/cli.rs). On the fast path
`classifier_args::split_format_flags` pulls the same flags out of the
argument list before the command is spawned.

`--csv` and `--tsv` are data for a pipeline: no row is dropped to save
tokens (`OutputFormat::is_table`).

## Input side: the rewrite hook

`trs rewrite` (src/rewrite.rs) is called by an agent's pre-tool event. It
reads the event from stdin (JSON, or a plain command string), decides, and
prints either nothing (leave it alone, exit 0) or the agent's own response
envelope with the rewritten command.

| Stage | Module | Job |
|---|---|---|
| Decide | `rewrite_decide` | Is this one flat command worth wrapping? Handles wrapper prefixes, env assignments, pipes; refuses what it cannot rewrite safely (see "What the hook refuses to rewrite" in [agent-integrations](development/agent-integrations.md)). |
| Never-wrap list | `rewrite_guard` | `rm`, `mv`, `sudo`, shell builtins and similar are never wrapped. |
| Soundness check | `rewrite_guard::accepted` | The rewrite may differ from the original only by an inserted `trs` (and `TRS_AGENT=` / `TRS_CTX=` tags). Anything else is dropped and the command runs as written. |
| Permission gate | `rewrite_gate`, `rewrite_perm_*` | Applies the agent's own allow/deny/ask rules to the original command, because agents match rules against the rewritten one. Result: `Skip`, `Allow` or `Defer`. |
| Envelope | `rewrite` | Per-agent wire format, keyed on `hook_event_name`. |
| Opt-outs | `rewrite` | A `TRS_SKIP=1` or `TRS_DISABLE=1` prefix passes the command through and logs a bypass entry. |

Agents come in three integration types (hook, plugin, rules file). The type
table, per-agent envelopes, permissions and test prompts are in
[`development/agent-integrations.md`](development/agent-integrations.md);
the registry of agents is `ai_tool.rs` (one `AiTool` variant and spec per
agent). Agent attribution rides on `TRS_AGENT=<label>` or the `--caller`
flag, and `trs stats --by-agent` reads it back.

`TRS_CTX` (src/repeat_output.rs) is set by hooks that can name the agent
session. An output byte-identical to one already shown in that session
prints a one-line marker instead, in the default format only.

## Output side: classifier and execution

`run_external` -> `classifier_exec::execute_and_parse`:

1. **Spawn** through `exec::build_command`. POSIX spawns directly; Windows
   goes through the shell so `.cmd` shims resolve. Stdin is inherited (a
   heredoc must not see EOF), stdout and stderr are piped.
   `tests/spawn_through_build_command.rs` keeps every other spawn on that
   helper.
2. **Classify** (`classifier::classify_command`): route by program basename
   and real subcommand (git global options are stripped first, runners like
   `npx` are unwrapped). Returns a parser or `None`. A structured-output flag
   (`--json`, `--porcelain`) or a help request returns `None`.
3. **Registry** (`command_registry`): one row per command with flat facts:
   keep ratio, stderr policy (merge stderr into the parser input or not),
   verbatim status. Dispatch logic stays in `classify_command` because it is
   control flow, not data.
4. **Pipeline** (`exec_pipeline::Pipeline`): the stages below.

### The 3-tier fallback

| Tier | When | Output |
|---|---|---|
| 1 Parser | A parser exists and its output is smaller | The structured summary |
| 2 Raw | Parse is no better, parsed nothing, or hides a failure | The raw output, byte for byte |
| 3 Cut | The parser errored or panicked | Head/tail cut at `passthrough_max_chars`, ending with `[trs:passthrough cut to N of M chars, full output: <path>]` |

Commands with no parser get `generic_compress` (ANSI and whitespace
cleanup). Before any parser runs, short inputs (below `min_input_chars`),
verbatim commands (`awk`, `jq`, `column`, ...), and requested machine
formats are printed as is. A parser estimated to keep over 90% of the input
is skipped for generic compression.

Guards in `Pipeline::pick`: never-worse (ties go to raw), truth guard (a
non-zero exit whose summary shows no failure prints the raw), and an
anchor guard (`anchor_guard`) that notices a 90% cut which lost most paths,
`file:line` refs and hashes. The child's exit code is always preserved, and
a failure adds a `[trs] exit N` footer (`exec_verdict`).

## Parsers

A parser is `trs parse <name>`: it reads text from a file or stdin and
prints the compact form. They live in `router/handlers/parse/`, one
family per file group, with data types in `router/handlers/types/`.
`Router::route` maps the `Commands` enum to handlers. The executor reuses
the same path: `Pipeline::run_parser` writes the captured output to a temp
file and routes a `Commands::Parse` through the router, capturing stdout
and catching panics. So `git status | trs parse git-status`, `trs git
status` and the hook all run the same parser code.

Other handlers (`search`, `replace`, `read`, `json`, `tail`, `clean`, `stats`,
...) are standalone commands, not output filters.

## Recovering what was cut

When a summary dropped content, the raw output is saved by `tee_output` to
`<trs dir>/tee/<timestamp>_<pid>_<cmd>.log` (mode 0600 on Unix, capped by
`tee_max_bytes`, oldest files pruned past `tee_max_files`) and a
`[trs] full output: <path>` line is printed. This happens on a
failure whose output was not printed whole, on `parse_out::mark_dropped`, on a mostly-cut large output (16 KB
and up, 90% or more removed), and on tier 3. `pointer_recall` measures
whether agents follow those pointers (`ptr` on the history line).

## Tracker, history and redaction

`tracker` appends one JSON line per run to `<trs dir>/history.jsonl`
(input and output bytes, saved percent, ms, cwd, agent, ok, ptr). It is
fire and forget: it must never fail or slow the command. The file rotates
into `history.YYYY-MM.jsonl`; `read_history` reads active plus archives and
`trs history --prune` deletes old archives. Failed runs and runs over 30 KB
raw stay out of savings percentages (`counts_toward_totals`).

The command string is passed through `redact_secrets` before it is written:
password and token flags, `password=x`, `Authorization` and `Cookie` headers, URL
credentials, private keys and known token prefixes. Each rule is compiled only for
a text that has one of its words. `trs report` and `trs debug-info` also pass the
saved output through `redact_output`.
It is heuristic and conservative, not a vault. The trs directory is
`$TRS_HOME` if set, else `~/.trs`; tests always set it.

## Config

`config::config()` is loaded once. The first file that parses wins:
`.trs/config.toml` in the working directory, then `<trs dir>/config.toml`,
then built-in defaults. It is not merged key by key. `[limits]` holds output
caps and the tee and passthrough sizes; `[hooks]` holds
`transparent_prefixes` and `pipe_status`. Reference:
[`features/configuration.md`](features/configuration.md).

## Subsystems around the core

- **init / uninstall** (`init*`, `ai_tool`, `uninstall*`): data-driven hook
  install from each agent's `HookSpec`, plus rules and plugin writers.
  `init_collision` detects other token-compression tools first and aborts
  unless `--replace` or `--force`. Writes to files a user also edits go
  through `fs_atomic`. Spliced blocks use the sentinels from `sentinel`.
- **output-saver** (`output_saver*`): the symmetric side. It installs a short
  rules block into each agent's global config to shorten replies. Check
  first; `--install` and `--remove` are explicit. See
  [`features/output-saver.md`](features/output-saver.md).
- **ingest** (`ingest/`): walks a repo (or `owner/repo`) and writes an
  LLM-ready digest: budget fit, git-aware subsets, compression levels,
  skip lists for lockfiles and generated files, HTML report.
- **doctor** (`doctor*`): a list of `Check`s with `Pass`, `Warn` or `Fail`;
  exit 1 only if one fails. Covers hooks, plugins, rules blocks, the
  output-saver, PATH, config and history writability, and agent doc size.
- **stats, discover, report, debug-info, benchmark, diff, audit-docs,
  upgrade**: read the history or the filesystem; none sit on the hot path.

## Module map by responsibility

| Responsibility | Where |
|---|---|
| Entry, arg shape, panic and stack handling | `main*`, `main_args` |
| Flags and subcommand definitions | `cli`, `commands*` |
| Command to parser routing | `classifier*`, `command_registry*` |
| Spawn, pipeline, verdict, exit codes | `exec*`, `classifier_exec`, `process*` |
| Parsers and standalone commands | `router/` |
| Raw recovery | `tee_output`, `pointer_recall`, `passthrough_cut`, `anchor_guard` |
| Hook | `rewrite*`, `safe_folds`, `repeat_output` |
| Agent registry, install, uninstall | `ai_tool`, `init*`, `uninstall*` |
| Output-saver | `output_saver*` |
| History and stats | `tracker`, `router/handlers/stats*`, `discover`, `rerun_rate` |
| Config | `config` |
| Project digest | `ingest/` |
| Health and diagnostics | `doctor*`, `debug_info`, `report` |

## Key design decisions

| Decision | Reason |
|---|---|
| Exit status is the verdict; parsers only describe | Parsers infer success from text and can misread. The truth guard and `set_child_exit` make the child's code authoritative. |
| Never worse than raw | A summary that is not smaller, or empty, is replaced by the raw output. Compression must not cost an agent a retry. |
| Hook edits text only by inserting `trs` | A broader rewrite once turned `S=x && rm -rf $S/*` into a deletion of `/*`. See [the incident](development/incidents/2026-11-29-rewrite-rm-rf.md). |
| Re-layout commands pass through byte for byte | For `awk`, `cut`, `jq` and the like, the whitespace is the payload. See [`support/safety.md`](support/safety.md). |
| Raw output is saved, not discarded | A cut is only safe if the full text is one read away. |
| Parser reuse via `trs parse` | One code path for pipes, direct runs and the hook, so tests cover all three. |
| Clap skipped for external commands | The hot path saves a few milliseconds per call. |
| Single binary, no runtime deps | Installs by copy on macOS, Linux and Windows. |
| Tracker never fails the command | Analytics are optional; the child's output and exit code are not. |
| Check-first installers | trs edits files users own, so it shows the change before making it. |
