# Output formats

Every trs command supports six output formats. Pick the one that
matches the consumer: humans / agents read compact, scripts read
json/csv/tsv. For the untouched output of a command use `trs raw <cmd>`.

| Flag | Name | Who it's for |
|---|---|---|
| *(default)* | compact | humans + agents, terse single-pass form |
| `--json` | JSON | scripts, dashboards, anything structured |
| `--csv` | CSV | spreadsheets, basic data import |
| `--tsv` | TSV | tab-friendly tooling (`cut -f`, spreadsheets) |
| `--agent` | agent | LLMs; the same as compact for most commands |
| `--raw` | plain | the parsed result without headings, one item per line. Not the command's own output |

Before the command a flag is always trs's: `trs --json git status`.
After the command it is trs's only when trs has a formatter for that
command and the command does not take the flag itself, so
`trs git status --json` and `trs --json git status` are equivalent.
Otherwise the flag belongs to the command and is passed on untouched:
`gh run list --json id,url`, `git log --raw`, `npm ls --json`,
`rg --stats`. After a bare `--` nothing is trs's. When in doubt, put the
flag before the command.

## Structured output is never rewritten

A command that was asked for a machine format (`--json`, `--porcelain`,
`--format json`, `-o=json`) is printed byte for byte, and so is any output
that is one JSON document, whatever command produced it (`curl`, `gh api`,
`kubectl -o json`). trs does not collapse spaces, fold repeats or cut long
lines in it.

## One document under `--json`

Stdout holds one JSON document, with no text footer after it, for every run of
a program and every command with JSON output.
Output that is already a JSON object stays one. A JSON array the program
printed is left as written. Anything else is wrapped as
`{"output": "...", "success": true}`, and a command that never started
prints `{"error": true, "success": false, "exit_code": 127, "message": "..."}`.
On Windows every `trs` command starts programs through `cmd`, so a missing one
is an ordinary failed run with `cmd`'s exit 1 and message.
Those commands print the same document when they fail, and so does a usage
error, with exit 2.

`--help` and `--version` keep their text. The commands that print text
(`init`, `uninstall`, `upgrade`, `report`, `output-saver`, `debug-info`,
`history`, `ingest`, `discover`, `audit-docs`) are wrapped like any program:
`output` holds what they printed and `stderr` their notes and progress.
They get no stdin under `--json`. A prompt with no answer does nothing and
exits 1 with a hint (`--yes` for `uninstall` and `upgrade`); this holds
without `--json` too, whenever stdin is closed. Answering `n` is not a failure.
A command line trs cannot read (an argument that is not UTF-8) runs as typed
and is wrapped the same way, cut like any passthrough; put trs flags before the
program there. A trs command given such an argument exits 2 and says so.

On failure `success` is `false`, `exit_code` holds the real status and
`full_output` is the path to the raw output. A cut output also gets
`full_output`. Objects trs changes are re-serialized with their keys in the same
order. The exit status of `trs` matches in every case.

A program that failed and printed only an error gave no answer, so the answers
of the summary are `null`: `trs --json git status` outside a repository has
`"is_clean": null`, not `true`. A search with no match did answer, and keeps
its empty lists. In a listing, `is_broken_symlink` is `null` when trs could not
look the link up, such as text piped to `trs parse ls`.

Stderr the summary did not read goes in a `stderr` key, cleaned and cut like
any passthrough, so `2>&1` still parses. A cut adds `full_output`. A JSON array
the program printed, or an object with its own `stderr` key, leaves that stderr
on stderr.

`trs run`, `trs is-clean` and `trs err` report a failure in that document alone,
with nothing on stderr, so `2>&1` still parses. `trs err` prints
`{"lines": [...], "errors": 1, "warnings": 0, "total_lines": 2, "success": false}`.
With `--csv` or `--tsv` it prints a `kind,line` table, where `kind` is `error`,
`warning`, `context` or `output`, and the header alone when nothing matched.

## Examples

### Compact (default)

```
$ trs git status
main [ahead 1]
unstaged (3):
  M src/main.rs
  M src/lib.rs
  M src/new.rs
```

### JSON

```
$ trs git status --json
{
  "branch": "main",
  "is_clean": false,
  "ahead": 1,
  "behind": null,
  "unstaged_count": 3,
  "unstaged": [
    { "status": "M", "path": "src/main.rs", "new_path": null },
    ...
  ],
  ...
}
```

It prints on one line; it is folded here to read it. `staged`, `untracked` and
`unmerged` have the same shape, each with its count.

### CSV

```
$ trs git status --csv
status,path,new_path,section
M,src/main.rs,,staged
M,src/lib.rs,,unstaged
??,src/new.rs,,untracked
```

### TSV

Identical to CSV but with tabs as separators. Preferred when the
data itself might contain commas. A tab, newline or carriage return inside a
field prints as `\t`, `\n` or `\r`, so a row stays one line with its columns.
The form is for reading: a literal `\n` in the data looks the same.

A table holds every row: `db`, `search`, `grep` and `err` skip the limits they
apply to compact output, and `trs search --limit` still applies. The `trs replace`
summary goes to stderr. A failed command keeps its table, with the exit code as the
verdict. Output with no columns of its own (a command trs has no table for,
`grep` without file names, `clean`, `trim`, `html2md`, the admin commands)
prints as a one-column `line` table: a `line` header, then each line of the
output as one row, unfolded and never cut. `raw`, `rewrite` (a hook's
protocol) and a command line with a non-UTF-8 argument print as they are.

### Agent

`trs git status --agent` prints the same as compact. It differs for a few test
runners, and `trs ingest --agent` prints the digest itself.

### Raw

```
$ trs git status --raw
M src/main.rs
M src/lib.rs
?? src/new.rs
```

`--raw` still goes through trs: repeated lines of a command without a parser are
folded. For the exact output, with the run still tracked in `trs stats`:

```
$ trs raw git status
On branch main
Your branch is ahead of 'origin/main' by 1 commit.
  (use "git push" to publish your local commits)
...
```

## When to use what

- **Default (compact)**: Claude / Gemini / Cursor agents, humans
  eyeballing a terminal. Best token-efficiency per line of signal.
- **JSON**: scripts, CI jobs, dashboards. `trs stats --json | jq`
  and similar pipelines.
- **CSV / TSV**: spreadsheets, BI tools, anything that expects
  tabular import. Rare in agent workflows.
- **Agent**: `trs ingest --agent` (prints the digest), and a few test
  runners. Elsewhere it is the compact form.
- **Raw**: a plain list of what trs parsed, for a quick `while read` loop.
- **`trs raw <cmd>`**: the command's own output, for debugging ("did the
  parser drop something?") or for a tool that expects it. `trs diff <cmd>`
  shows both side by side.

## Built-in tools vs wrapped commands

Built-in trs commands (`trs json`, `trs search`, `trs stats`, etc.)
produce the same six formats via the same flags.

Wrapped commands (`trs git status`, `trs cargo test`, etc.) produce
the six formats from the parsed structured output. For commands that
fall to the **generic compression** path (no dedicated parser), only
compact is specific to it: `--json` wraps the text in `output`, and `--csv` and
`--tsv` print a one-column `line` table.

## See also

- [`docs/support/commands.md`](../support/commands.md): which
  commands have dedicated parsers (and thus full format support) vs
  generic fallback.
- [`docs/features/stats.md`](./stats.md), `trs stats --json` format
  example with the full schema.
