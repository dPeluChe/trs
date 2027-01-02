# Contributing to trs

Thanks for your interest in contributing! trs is a personal project that grew into something useful, and contributions are welcome, whether it's a new parser, a bug fix, or just better docs.

## Getting started

```bash
git clone https://github.com/dPeluChe/trs.git
cd trs
cargo build
cargo test
```

All three checks must pass before submitting a PR:

```bash
cargo fmt -- --check           # formatting
cargo clippy --all-targets -- -D warnings    # no warnings allowed
cargo test                     # the whole suite, 0 failures
```

The repo ships a pre-push hook that runs these automatically. Activate it once after cloning:

```bash
git config core.hooksPath .githooks
```

## Code guidelines

### File size
- **Max 500 lines per code file**, blank lines and comments included (`tests/file_size.rs`). If a file grows past this, split it.
- Rust allows multiple `impl` blocks in separate files, use this pattern.
- Tests go in `tests/` (integration) or `src/*_tests.rs` (unit). A new file in `tests/` needs its line in
  `tests/all.rs`, the one program that holds them all; `cargo test cli_trim` runs one file.

### Naming
- Parser files: `{tool}_parse.rs` + `{tool}_format.rs` (e.g. `npm_parse.rs`, `npm_format.rs`)
- Test files: `cli_{feature}.rs` for a test that runs the binary (e.g. `cli_trim.rs`); older ones are `test_{feature}_{category}.rs`
- Fixture data: `tests/fixture_data/{tool}_{scenario}.txt`

### Style
- Run `cargo fmt` before committing. No exceptions.
- No `unwrap()` in production code, use `?` or explicit error handling.
- `unwrap()` is fine in tests.
- Prefer simple code over clever code. Three similar lines > premature abstraction.
- Don't add doc comments to every function, only where the logic isn't obvious.

### Writing
- No em dashes (`—`) in anything a person reads: CLI strings, docs, comments,
  commit messages. It is the strongest "a model wrote this" marker, and the
  rules block trs installs into every agent config bans it, so the tool holds
  itself to it. Use a colon for a label and its explanation, a comma for an
  aside, a period for two independent clauses.
- Two exceptions: a `—` cell standing in for "no value" in a table, and a
  numeric range (which takes an en dash, `–`).
- Check before pushing: `grep -rn '—' src/ docs/ README.md`.

### Tests
- Every new parser needs at least 3 tests: basic input, edge case, empty input.
- Integration tests (in `tests/`) test the CLI binary end-to-end.
- Unit tests (in `src/`) test individual functions.
- Don't assert on timing (`duration_ms > 0`), fast CI runners can complete in <1ms.
- Tests that hit the live network must be `#[ignore]`d (they're not a CI gate: a
  flaky endpoint shouldn't redden the build). Run them with `cargo test -- --ignored`.
- Fixture files go in `tests/fixture_data/`. Add `!tests/fixture_data/*.log` patterns to `.gitignore` if needed.

## Adding a new parser

This is the most common contribution. Here's the process:

### 1. Add the command variant

In `src/commands_parse.rs`, add a new variant to `ParseCommands`:

```rust
/// Parse {tool} output
ToolName {
    #[arg(short, long)]
    file: Option<PathBuf>,
},
```

### 2. Create the parser

Create `src/router/handlers/parse/{tool}.rs`:

```rust
use super::super::common::{CommandContext, CommandResult, CommandStats};
use super::ParseHandler;
use crate::OutputFormat;

impl ParseHandler {
    pub(crate) fn handle_tool_name(
        file: &Option<std::path::PathBuf>,
        ctx: &CommandContext,
    ) -> CommandResult {
        let input = Self::read_input(file)?;
        let input_bytes = input.len();

        // Parse the input...
        let output = "...";

        print!("{}", output);
        if ctx.stats {
            CommandStats::new()
                .with_reducer("tool-name")
                .with_input_bytes(input_bytes)
                .with_output_bytes(output.len())
                .print();
        }
        Ok(())
    }
}
```

### 3. Wire it up

- `src/router/handlers/parse/mod.rs`: add `pub(crate) mod {tool};` and the dispatch match arm
- `src/classifier.rs`: add the subcommand → parser dispatch in `classify_command()`
- `src/commands_parse_with_file.rs`: add to `with_file()`
- `src/command_registry.rs`: add **one row** to `REGISTRY` with the command's
  flat facts: aliases, the `known` flag, `keep_ratio`, and stderr policy.
  This is the single source of truth: keep_ratio, stderr handling and coverage
  stats all read from it.

### 4. Handle stderr (if needed)

Some tools write their primary output (errors, warnings, results) to stderr
(clippy, eslint, gcc). Set the `stderr` field on the command's `REGISTRY` row
in `src/command_registry.rs`: `Stderr::Always`, or `Stderr::Subcmds(&[...])`
for subcommand-scoped cases like `cargo build` vs `cargo test`.

### 5. Add tests

At minimum:
```rust
#[test]
fn test_parse_tool_basic() { ... }

#[test]
fn test_parse_tool_empty() { ... }

#[test]
fn test_parse_tool_edge_case() { ... }
```

### 6. Update docs

- `README.md`: add the command to the appropriate section
- `docs/support/commands.md`: add the subcommands it parses
- `docs/roadmap/completed/YYMM.md`: document what you did and why

## Proposing new commands

Before building a new parser, open an issue with:

1. **Command**: what command are you parsing? (e.g. `terraform plan`)
2. **Raw output**: paste a sample of the raw output (anonymized)
3. **Proposed compact output**: what should trs show instead?
4. **Reduction estimate**: roughly what % smaller?

This helps us discuss the design before you invest time coding it.

### Good candidates for new parsers
- Commands with verbose, structured output (tables, logs, status reports)
- Commands that AI agents run frequently
- Commands where >50% of the output is noise

### Not a good fit
- Commands that already output compact data
- Commands where every byte matters (losing info is worse than saving tokens)
- Highly specialized tools used by <100 people

## Project structure

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the module map. Key directories:

```
src/
├── command_registry.rs    # Single source of truth: per-command facts
│                          #   (aliases, known, keep_ratio, stderr)
├── classifier.rs          # Subcommand → parser dispatch
├── router/handlers/parse/ # All input parsers live here
└── router/handlers/       # Built-in tools (search, replace, json, read...)

tests/
├── cli_*.rs               # CLI integration tests
├── test_*.rs              # Feature-specific tests
└── fixture_data/          # Test input files
```

## Commit messages

We use [Conventional Commits](https://www.conventionalcommits.org), the
changelog and release notes are generated from them, so the prefix matters.

```
feat(kubectl): add parser for pod/service output
fix(git): correct status grouping for >20 files
docs: update README with benchmark table
refactor(classifier): split arg preprocessing into classifier_args
```

Types that surface in the changelog: `feat`, `fix`, `perf`, `refactor`,
`docs`, `test`, `ci`/`build`, `chore(deps)`. `chore`/`chore(release)`/`release`
are skipped. Breaking changes: add `!` after the type (`feat!:`) or a
`BREAKING CHANGE:` footer.

Include `Co-Authored-By` if pair-programming with AI.

## Releasing

The changelog is automated with [git-cliff](https://git-cliff.org)
(config: [`cliff.toml`](cliff.toml)) from the Conventional Commits above.

1. On a branch that has everything in `main`: `scripts/release.py prepare X.Y.Z`. It
   sets the version in `Cargo.toml`, `Cargo.lock` and the docs that name it
   (`scripts/pinned-versions.json`; a test fails when one is left behind), regenerates
   `CHANGELOG.md` with git-cliff and the codebase digest, and compares the release
   build with the last published one (`scripts/diff-release.py`). It commits nothing,
   and after a fix it can run again.
   The npm packages need no bump: `release.yml` sets every npm version from
   the tag when it publishes, so their committed versions stay as they are.
2. Read the new section of the changelog. Explain every group of differences in the
   release PR: a change made on purpose, or a regression to fix first.
3. Commit (`chore(release): vX.Y.Z`) and merge to `main`.
4. When CI is green in `main`, tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.
   The pre-push hook asks GitHub about that commit and does not repeat the suite. Before
   CI ends, or without `gh`, it runs the whole suite here.
5. Free the disk the release left behind, as soon as the tag is
   pushed: `scripts/post-release-clean.sh --wait --yes` (it waits for the
   release run, and without `--yes` it only shows what it would do). Cargo never
   removes old build output, so `target/` grows by gigabytes (22 GB after a
   few weeks here, nearly all of it this crate's own test binaries and
   incremental caches). The script checks that the tag's release workflow
   succeeded, removes this crate's artifacts and keeps the compiled
   dependencies; rebuilding everything of ours takes about 15 seconds.
   `--if-over 10 --yes` does the same mid-development only when `target/`
   is over 10 GB.
6. Check what people get: `scripts/release.py verify`. It compares the five binaries
   with their sums, reads the six npm packages and the site, and installs trs both ways
   in a temporary folder. `--docker` also tries the Linux binary on several distros
   and the npm package on Alpine.

The tag triggers `release.yml`. It stops before building when the tag is not `v` and
the version in `Cargo.toml`, or its commit is not in `main`. Then it builds the
binaries, signs where they came from (`gh attestation verify`), **regenerates the
GitHub Release notes for that tag with git-cliff** (grouped by type, not a
raw PR list), and publishes the npm packages, the base one last. Devs watching the repo get the
release notification; npm and GitHub both show the same curated changelog.

## Questions?

Open an issue. There's no wrong question.
