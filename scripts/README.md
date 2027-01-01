# scripts/

The first lines of each file say how to call it. Extend one of these before writing a new script.
The benchmarks have their own list in
[`docs/development/benchmarks/`](../docs/development/benchmarks/README.md).

| Script | What it does |
|---|---|
| `with-target.sh` | Runs a command (`cargo test`, `repokit gate`) in any git worktree with one shared `target/`: one command at a time, and never the tests another worktree built |
| `release.py` | `prepare X.Y.Z` does the version, docs, changelog, digest and comparison of a release. `verify` checks what people can install after the tag |
| `diff-release.py` | What this build prints differently from a published release: every stored output through every parser, and your own commands through the hook. Run it before a release, or with `--only ls` while you change one parser |
| `sync-codebase-digest.sh` | Regenerates `docs/development/codebase-digest.md` |
| `docker-smoke.sh` | Starts a Linux binary on several distros. `TRS_BINARY=` takes a released one |
| `post-release-clean.sh` | Waits for the release run, then removes this crate's build output |
| `sync-version.sh` | Copies the version to the npm packages, to try the packaging by hand |
| `context-cost.py` | What fills an agent's context, from your own Claude Code sessions |
| `reread-overlap.py` | How much of what an agent reads it had already read |
| `transcripts.py` | What the scripts that read those sessions share (a module, not a command) |
| `published.py` | What the release scripts share: downloading a release and checking its sums (a module) |
| `pinned-versions.json` | The places in the docs that name the current version. `release.py` changes them and `tests/docs_version_sync.rs` checks them |

## Not tools

- **Running one test** (`cargo test rewrite`, `cargo test --test cli_plugin_templates`): cargo
  already takes a name, and a second name for it would save nothing.
