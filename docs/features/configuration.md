# Configuration

trs works without any configuration: every default is tuned for
sensible output on typical workloads. Create a `config.toml` only
when you need to tighten or loosen specific limits.

## Files

trs reads the first of these that exists and parses. The project file replaces
the home file, they are not merged:

1. **`.trs/config.toml`**: project config, committed to the repo.
2. **`~/.trs/config.toml`**: per-user config, applied everywhere else.

The project file applies without asking, also in a repo you have just cloned. It
can cut outputs shorter and add [wrappers](#hook-time-wrappers), and that is all: it
runs nothing, and a command behind one of its wrappers is never approved for you, even
when your own rules allow the command inside. To ignore it, delete the file.

A key you leave out keeps its default. A key trs does not know is ignored
without a warning.

### Data directory

History, saved raw outputs (`tee/`), ingest digests and the per-user
`config.toml` live in `~/.trs`. Set `TRS_HOME` to use another directory.
trs's own `.cargo/config.toml` sets it to `target/test-trs-home` for
`cargo test` and `cargo run`, so developing trs never writes your real
history.

### Update check

`trs --version` and `trs doctor` in a terminal check for a new release at
most once a day (see [upgrade](upgrade.md#new-version-notice)). Set
`TRS_NO_UPDATE_CHECK=1` to turn it off.

## Tunable limits

```toml
[limits]
grep_max_results = 200           # max files shown by trs grep
grep_max_per_file = 25           # max matches shown per file
status_max_files = 15            # staged and unstaged files in trs git status
status_max_untracked = 10        # untracked files in trs git status
passthrough_max_chars = 2000     # truncation ceiling on raw-fallback output
min_compression_pct = 10         # a cut smaller than this prints the original
min_input_chars = 0              # outputs shorter than this are not parsed
tee_max_bytes = 1048576          # size limit of one saved raw output
tee_max_files = 20               # how many saved raw outputs to keep
```

### `grep_max_results` and `grep_max_per_file`

How many files `trs grep` shows, and how many matches in each. Raise them when
searching for rare keywords in large monorepos; lower them when the agent is
getting overwhelmed. `trs search` does not read them: use its `--limit`.

### `status_max_files` and `status_max_untracked`

`trs git status` caps the staged and unstaged lists at the first and the
untracked list at the second, so the output stays bounded in the middle of a
big refactor. The counts are always complete.

### `passthrough_max_chars`

When a parser errors out mid-parse, trs falls back to truncated
passthrough rather than silent failure. This is the truncation
ceiling. Default 2000 chars. The full raw output is saved to
`~/.trs/tee/` and its path printed, this limit only affects what flows into
the agent's context. Inside the ceiling trs keeps the head, the tail, the
error lines of the middle, then lines carrying an identifier that appears
nowhere else in the output (a UUID, a hash, a URL), so the agent does not rerun
a narrower query to find it. All of that shares the ceiling, so a log where
every line has its own id still shrinks.

## Real exit status for piped checks

`cargo test 2>&1 | tail -8` exits 0 when the tests fail, because a pipeline
reports its last command. With this option the hook turns on `pipefail` for that
pipeline, so a failing check returns its real status. Off by default.

```toml
[hooks]
pipe_status = true
```

Output doesn't change, only the exit status. `cargo test | tail -8` becomes:

```sh
([ -n "$BASH_VERSION$ZSH_VERSION" ] && set -o pipefail; cargo test | tail -8)
```

It applies only when all of this is true, and otherwise the command runs as
written:

- It is the last statement, the only status the shell reports. Earlier lines and
  `&&` segments stay as they are, and a following `;`, `&&` or `||` turns it off.
- The left side is a build, test or lint tool (`cargo test`, `npm run build`,
  `pytest`, `make`, `tsc`...). Commands like `grep` and `find` are left out: a
  non-zero status from them doesn't mean something failed.
- There is one plain pipe into `tail` or `grep`. `head`, `tail -f` and `grep
  -q/-m/-l` stop reading early, which pipefail would report as a false failure
  (141).

Shells without pipefail keep today's behavior, and it does nothing on Windows.

## Hook-time wrappers

Some workflows put a wrapper in front of every command: `direnv exec
.`, `docker exec myapp`, `shadowenv exec --`. Without help, the
rewrite layer can't see past the wrapper and the inner command stays
uncompressed. Register the wrapper as a transparent prefix and trs
will strip → route → re-prepend:

```toml
[hooks]
transparent_prefixes = [
  "docker exec myapp",
  "direnv exec .",
  "shadowenv exec --",
]
```

With that, `docker exec myapp git status` rewrites to `docker exec
myapp trs git status`, the wrapper still runs, but the inner
command flows through trs.

Matching is literal: no patterns. Built-in wrappers (no config
needed):

- **Shell builtins**: `noglob`, `command`, `builtin`, `exec`,
  `nocorrect`.
- **Process wrappers**: `time`, `nohup`, `setsid`, `unbuffer`,
  `stdbuf`.
- **Venv runners**: `poetry run`, `uv run`, `pdm run`. The inner
  command is passed through uninterpreted, so `poetry run pytest -v`
  routes the pytest parser correctly.

Notably NOT recognized (and why): `bun run <script>`, `pnpm run
<script>`, `npm run <script>`, `yarn <script>`, and `npx <pkg>`, 
the token after the wrapper is a script name or package name, not a
command. Stripping would break (e.g. `bun run trs typecheck` would
look for a script literally named "trs"). These are routed at the
classifier layer instead.

## Bypassing trs for a single command

Two equivalent env-var prefixes disable trs for one invocation:

```bash
TRS_SKIP=1 git log --pretty=format:'%H %s'
TRS_DISABLE=1 npx tsc --noEmit
env TRS_DISABLE=1 cargo test     # env-wrapped form also works
```

Both are recognized at the hook layer (the bypass is logged for
attribution, see `stats --by-agent` BYPASS column) and at the plain-
text rewrite path. The shell strips the env-var assignment before
executing the downstream program, so the bypass is transparent to
git / cargo / etc.

## See also

- [`docs/features/doctor.md`](./doctor.md): health check.
- [`docs/support/commands.md`](../support/commands.md): which
  commands use which limits.
