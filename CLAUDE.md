# CLAUDE.md

Agent instructions for this repo live in [`AGENTS.md`](./AGENTS.md). Start
there. This file carries only the config the ship gate reads.

Personal agent setup (skills, flow imports) belongs in your own global config,
not here: this file is committed and shared by every contributor.

## ship config

The commands live in [`.repokit.yml`](./.repokit.yml).

```yaml
merge_policy: ask   # auto | ask
simplify: 500       # run /simplify only if changed LOC > N (off = only on request)
```

## Git hooks

[repokit](https://github.com/dPeluChe/repokit), installed once per machine,
checks every commit for secrets and runs the `push` checks of `.repokit.yml`.
`repokit gate` runs all of them before a PR.

Run `git config core.hooksPath .githooks` once per clone: nothing turns it on by
itself. Its `pre-push` mirrors CI (`fmt`, `clippy` and the full test suite) for
everyone, with or without repokit.

## Release

Before the version bump, `scripts/diff-release.py` compares the release build with the last
published one; the release PR explains every group of differences it prints.

Tagging `vX.Y.Z` triggers `.github/workflows/release.yml` (5 binaries + npm
publish + GitHub Release). Bump `Cargo.toml` (and the pinned version in
`docs/index.html`, `docs/support/install.md`, `docs/install.sh`; a test checks),
regenerate `CHANGELOG.md` with
`git cliff -o CHANGELOG.md --tag vX.Y.Z`, merge, then tag. A tagged run uses
the workflow at the tag's commit, so fixing a failed release means re-tagging,
not re-running.

The last step after pushing the tag is the cleanup:
`scripts/post-release-clean.sh --wait --yes` waits for the release run of
that tag and then removes this crate's build output (about 20 GB after a few
weeks of work), keeping the compiled dependencies, so the next build takes
~15 s. It cleans only if the run ends in `success` (without `--yes` it is a
dry run, without `--wait` it refuses a run still in progress).
During development `scripts/post-release-clean.sh --if-over 10 --yes` frees
`target/` only when it has grown past 10 GB. It never touches `~/.cargo`,
`~/.trs` or git.
