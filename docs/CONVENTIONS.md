# Conventions

The rules a change to trs is held to. The long form, with the parser
walkthrough, is [`CONTRIBUTING.md`](../CONTRIBUTING.md); agent-specific
guidance is in [`AGENTS.md`](../AGENTS.md); the machine-readable gate
commands are in [`.repokit.yml`](../.repokit.yml).
How the pieces fit together is in [`ARCHITECTURE.md`](ARCHITECTURE.md).

## Gates

Run before every push. CI runs the same on ubuntu, macOS and Windows, and
the tracked `.githooks/pre-push` mirrors it (a tag on a commit that CI passed in
`main` does not repeat it).

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --no-fail-fast
```

- Zero warnings. `cargo fmt` before committing, no exceptions.
- `--no-fail-fast` so one failing suite does not hide the others.
- Activate the hooks once: `git config core.hooksPath .githooks`.
- Several agents building on one machine: cap each one with
  `CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=4`. CI keeps the defaults. In git
  worktrees, `scripts/with-target.sh` does it and shares one `target/` between them.
- Workflows pin every action by commit SHA with the exact version in a comment
  (Dependabot moves both), name their `permissions`, and build with `--locked`.
- Shell and Python scripts pass `shellcheck` and `ruff check`; CI runs both.
  `ruff.toml` names the rules, so every ruff version gives the same answer.
- `cargo audit` covers advisories. There is no `cargo deny`: every dependency
  comes from crates.io, and licenses are looked at when one is added.
- CI does not run `repokit gate`. It runs the same lint, build and tests from
  public tools, so a contributor never needs repokit to get a green PR.
- `allow(dead_code)` and `allow(unused)` are not allowed in shipped code:
  delete what is unused (`tests/no_dead_code_allows.rs`).
- No fixed-byte slices of user text (`&msg[..77]`): they panic on a multibyte
  character. Use `text_util::truncate` or `truncate_chars`
  (`tests/no_fixed_byte_cuts.rs`).

## File size and the modular split

- **500 lines at most per code file**, all of them counted (`wc -l`), tests and
  scripts too. `tests/file_size.rs` fails on a longer one and holds the list of
  exceptions, each with its reason. Data, the site and generated files do not
  count. `.repokit.yml` has the same number, but repokit leaves out blank lines
  and comments, so the test is the strict one.
- Split by responsibility, not by line count. The pattern is a small
  coordinator plus siblings named after the part they own:
  `rewrite.rs`, `rewrite_decide.rs`, `rewrite_guard.rs`, `rewrite_gate.rs`;
  `init.rs`, `init_install.rs`, `init_collision.rs`.
- Rust allows several `impl` blocks for one type across files. Use that
  rather than a god object.
- A module's `//!` header says what it owns and what lives next to it.
- Flat per-command facts go in one row of `command_registry.rs`, not in
  several matches.
- Prefer simple code to clever code. Three similar lines beat a premature
  abstraction. Doc comments only where the logic is not obvious.

## Tests

| Kind | Where | Name |
|---|---|---|
| Unit | beside the code: `feature_x.rs` + `feature_x_tests.rs` | `#[cfg(test)] #[path = "feature_x_tests.rs"] mod tests;` at the end of `feature_x.rs` |
| Router and parser unit | `src/router/tests/` and `*_tests.rs` next to the parser | by command, e.g. `parse_grep.rs` |
| CLI integration | `tests/cli_{area}.rs` | run the real binary |
| Other integration | `tests/test_{feature}_{category}.rs` | e.g. `test_replace_edge.rs` |
| Fixtures | `tests/fixture_data/{tool}_{scenario}.txt` | real captured output where possible |

- A new file in `tests/` needs its line in `tests/all.rs`, the one program that
  holds them all (a test fails without it). `cargo test cli_trim` runs one file.
- A new parser needs at least three tests: basic input, an edge case, empty
  input.
- `unwrap()` is fine in tests.
- Do not assert on timing (`duration_ms > 0`): fast runners finish in under a
  millisecond.
- Cargo sets `TRS_HOME` to `target/test-trs-home`, shared by every test. A test
  that reads back what trs stored sets its own folder; no test changes the
  environment of its process (`set_var`).
- A test waits for what it expects, not for a fixed time.
- A test that creates a program and runs it uses `fake_program`,
  `write_program` or `copy_program` from `tests/support/`. Written with
  `std::fs`, it fails at random on Linux with "Text file busy".
- Tests that touch the live network are `#[ignore]`d; run them with
  `cargo test -- --ignored`.
- Tests that write trs data set `TRS_HOME` to a temp dir so they never touch
  the real `~/.trs` (see `tests/support/`).
- Guard tests pin invariants (`docs_version_sync`, `docs_voice`,
  `spawn_through_build_command`, `cli_subcommands_reach_clap`). If one fails,
  fix the cause rather than loosening the test.

## Error handling and exit codes

- **No `unwrap()` in production code.** Use `?` or handle the case. `expect`
  is reserved for startup invariants that cannot fail in practice.
- **Ignoring an error** (`let _ =`, `.ok()`) is fine in three cases: a record
  of use that must never break the user's command (history, reads, update
  check), cleaning up a file trs wrote itself, and a write to a stream whose
  reader is gone. Anywhere else report it, or write why it does not matter.
- Handlers return `CommandResult` (`CommandError`: `ExecutionError`,
  `InvalidArguments`, `IoError`, `Reported`). `Reported` means the output
  already said what went wrong; exit with the code and print nothing more.
- Under `--json`, a failure with no child output still prints one JSON
  document on stdout (`exec_verdict::exit_with_error`), never stderr noise
  that would break a `2>&1` pipe.
- Exit codes trs sets itself:

  | Code | Meaning |
  |---|---|
  | child's code | A wrapped command exits with its own status. A signal gives `128 + signal`. |
  | 127 | Command not found |
  | 126 | Command found but could not start |
  | 141 | Closed pipe (`trs ... \| head`) |
  | 2 | Unknown tool name, or arguments trs cannot read |
  | 1 | `trs doctor` found a failing check, or `init`, `uninstall` or `output-saver` could not write or remove a file |
  | 101 | The worker thread panicked |

- Bookkeeping (history, tee, update checks) is best effort and must not
  fail the command the user asked for.
- Never make a summary worse than the raw output: if in doubt, print raw and
  save the full text (see the 3-tier fallback in
  [`ARCHITECTURE.md`](ARCHITECTURE.md)).
- Anything that edits a file the user also edits goes through `fs_atomic`, and
  reads it with `read_config`: a file that cannot be read is not an empty one.

## Writing

- **No em dashes** (the long dash character) in anything a person reads: CLI
  strings, docs, comments, commit messages. Use a colon for a label and its
  explanation, a comma for an aside, a period for two independent clauses.
  Exceptions: a lone dash in a table cell meaning "no value", and numeric
  ranges (en dash). Check with `rg '\x{2014}' src docs README.md`.
- Keep `AGENTS.md` and `CLAUDE.md` short. They are re-read every session.
- Docs are served by GitHub Pages (Jekyll). A literal double curly brace in
  a Markdown file stops the build; `docs/_config.yml` excludes the code
  digest for that reason.

## Commits and PRs

- [Conventional Commits](https://www.conventionalcommits.org/): `feat:`,
  `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `bench:`, optionally with
  a scope, e.g. `feat(output-saver): ...`. PR number goes in the subject on
  merge.
- `CHANGELOG.md` is generated with `git cliff` at release time. Do not edit
  it by hand, and do not bump the version outside a release.
- Release steps are in `CLAUDE.md` under "Release".
- Keep a change small and focused, and update the docs and
  `docs/roadmap/completed/` entry that describe it.

## Naming

- Parser files: `{tool}_parse.rs` and `{tool}_format.rs` (`npm_parse.rs`,
  `npm_format.rs`), under `src/router/handlers/parse/`.
- Wiring a parser: variant in `commands_parse.rs`, arm in
  `classify_command`, one row in `command_registry.rs`. The full steps are in
  [`CONTRIBUTING.md`](../CONTRIBUTING.md#adding-a-new-parser).
