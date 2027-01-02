# Safety guarantees

trs sits between the user / agent and the underlying tools, so the
worst failure mode we can have is corrupting output or breaking an
exit-code contract. These are the guarantees trs holds to keep
that from happening.

## Command hygiene

- **The agent hook blocks `--no-verify` on `git commit` / `git push`.** Pre-commit
  and pre-push hooks are there for a reason, agents that default to
  bypassing them can ship broken code. The hook refuses the bypass anywhere
  in the command (after a newline or `;`, in `$(...)`, before a pipe,
  with `git -C dir`, and for `git commit -n`); users
  who explicitly want it can still invoke git directly (`TRS_SKIP=1`).
- **`--json` / `--porcelain` passthrough.** When the wrapped tool
  already has a structured mode, trs doesn't re-parse its output, 
  the structured form passes through untouched.
- **Exit codes always propagated.** If the wrapped command exits 1,
  trs exits 1. Scripts and CI relying on exit codes keep working.
- **A partial run never reads as complete.** `search`, `replace`,
  `find` and `ingest` name what they could not read and exit 2, as
  grep does. See [partial runs](commands.md#partial-runs).
- **Never silently change semantics.** No rewrites that would change
  what the tool does, only how its output is presented.

## Parser safety

- **Parser errors fall back to truncated passthrough.** If a parser
  errors mid-parse, trs emits the raw output (truncated to
  `passthrough_max_chars`) rather than silently losing content. The
  full raw output is saved to `~/.trs/tee/` and its path printed.
- **`trs read` never strips content from data files.** JSON, YAML,
  TOML, XML, and CSV files are returned verbatim, stripping
  comments or "aggressive" signature extraction only applies to
  source-code files where the syntax supports it unambiguously.
- **Verbatim commands are handed back byte for byte.** `awk`, `cut`,
  `tr`, `sort`, `uniq`, `column`, `fold`, `nl`, `iconv`, `xxd`, `od`,
  `hexdump`, `base64`, `jq`, `yq`, `printf` and friends re-lay-out
  their input, so runs of spaces and blank lines are the payload, not
  noise. Generic compression collapses exactly those, which turned
  `awk 'NR<=4' x.py` into Python with every indent flattened to one
  space. trs neither rewrites these at the hook nor compresses them
  when called directly, at any output size. The same holds for a script
  that runs one of them anywhere (`bash -c "cd x && awk …"`).
  The hook only notes which files they read, in `~/.trs/reads/` on this
  machine: names, not contents, for this month and the one before.
  `trs report` does not include them. See
  [`trs stats --reads`](../features/stats.md#--reads-which-files-agents-open).

## Failure recovery

- **`~/.trs/tee/` log dir.** When trs cuts an output, or a command
  fails, the full stdout + stderr is stored here, keyed by timestamp,
  and the path is printed (`[trs] full output: <path>`, or the
  `full_output` field in `--json` objects). Output trs leaves whole is
  not copied, and a failure whose whole output was printed (under 16 KB)
  ends in `[trs] exit N` with no path.
- **`trs debug-info` bundles.** When reporting a bug or asking for
  help, `trs debug-info -o trs-debug.txt` packages version, platform,
  doctor checks, recent history, and the three most recent tee logs
  into a single paste-ready report.

## Credentials

- **The history masks what looks like a credential** before it writes a command:
  tokens with a known prefix, `password=...`, `--token ...`, `Authorization:` and
  `Cookie:` headers, `user:pass@host`, and `-p` for the programs where it is the
  password (`mysql`, `docker login`, `sshpass`, `mongosh`).
- **`trs debug-info` and `trs report` mask the saved output too**, private keys and
  `.env` lines included, and write a file that only you can read.
- **It goes by shape, so it is not a guarantee.** It does not know a hostname, a
  client's name or a password on its own. Read a report before you post it.
- **`~/.trs` is for you only.** trs creates it so that no other user of the computer can
  open it. A folder from before 0.14.4 can still be open: `trs doctor` says so, and
  `chmod 700 ~/.trs` closes it.
- **The logs in `~/.trs/tee/` are not masked.** They are the raw output that a cut
  summary points to, in a folder that only you can read.

## Permissions

In Claude Code your own permission rules still apply. A command that matches a
`deny` or `ask` rule is not rewritten, so Claude handles it exactly as before;
trs only approves a command when you allowed it (or it only reads).

In Codex every rewrite carries an `allow`, because Codex takes a changed command in no
other form. It approves nothing: the changed command goes through Codex's own approval
policy and sandbox like any other. A command that one of your `.rules` matches is not
rewritten, so the rule still sees the original. Details of each agent:
[`agent-integrations.md`](../development/agent-integrations.md).

Codex and the Grok Build app run commands in a sandbox that cannot write outside the
project. `trs init` lets it write `~/.trs`, where the history, the saved outputs and
your `config.toml` are, so an agent in there can change those too. It does not when trs
itself is in that folder (`~/.trs/bin`, from old installs): the hook runs outside the
sandbox, and an agent could replace it.

## Install-time safety

- **Collision detection in `trs init`.** Before writing any hook
  config, trs scans for hooks from other token-compression tools
  (following `@imports` too) and aborts by default. Running two
  compressors on the same command risks garbled output. `--replace`
  cleanly scrubs the competitor's hook; `--force` installs alongside
  (not recommended).
- **Pre-upgrade validation.** `trs upgrade` runs three guards before
  touching any config file: spawn sanity (new binary executes),
  version bump (a higher version, not the same or an older one), and
  JSON validity on hook configs that would be edited. It runs the
  installer of the release's tag, which checks the download against
  `SHA256SUMS`. See [`docs/features/upgrade.md`](../features/upgrade.md).

## See also

- [`docs/features/doctor.md`](../features/doctor.md): health check
  that surfaces any config drift or unexpected state.
- [`docs/features/upgrade.md`](../features/upgrade.md): upgrade
  pre-flight validations.
- [`docs/support/other-token-savers.md`](./other-token-savers.md), 
  migration notes from other tools in the space.
