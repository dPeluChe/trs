# `trs upgrade`: re-run the install pipeline for the latest release

`trs upgrade` detects how trs was installed on your machine and runs
the matching install command so you don't have to remember which
channel you used.

Added in v0.5.8.

## Quick reference

```bash
trs upgrade                # detect + confirm + binary + refresh configs
trs upgrade -y             # skip confirmation (useful for scripts / cron)
trs upgrade --check        # dry-run: latest release, detection, planned commands
trs upgrade --binary-only  # upgrade only the binary, skip config refresh
```

## What gets upgraded

By default `trs upgrade` runs three steps in order:

1. **Binary**: the shell install command for your detected channel
   (curl|sh or npm). See the detection table below.
2. **Hooks**: `trs init --all --global --force` refreshes every
   configured agent with the latest hook templates, and installs the hook in
   any other agent it detects. Existing
   user-added hooks on the same event are preserved (the JSON merge
   only replaces trs's own entries).
3. **Output-saver**: `trs output-saver --refresh` re-installs the
   rules block **only** where it's already present. Agents that
   never had output-saver installed are left untouched.

Pass `--binary-only` to skip steps 2 and 3, useful when you want to
upgrade the binary without re-touching any config files (e.g. you
have manual edits that shouldn't be overwritten).

The refresh steps run the **new** `trs` by its full path, so they pick up
whatever template changes shipped with the upgrade. A different `trs` that
comes first in the PATH is not used.

When you are already on the latest release, `trs upgrade` says so and changes
nothing.

### Pre-refresh validations

Before `trs upgrade` touches any config file, it runs three guards:

1. **Spawn sanity**: invokes the new `trs --version` and confirms it
   executes cleanly. A corrupt binary aborts here instead of going on
   to write configs through a broken tool.
2. **Version bump**: confirms the new binary reports a higher version
   than the one that was running. The same version is a silent no-op (npm
   serving an old cached package), and a lower one would write old templates
   over your configs. In both cases it says so and the configs stay as they
   were.
3. **JSON validity**: parses the Claude, Gemini, Cursor and Factory Droid
   hook configs (`~/.claude/settings.json`, `~/.gemini/settings.json`, etc.). If
   any is corrupt, aborts with the exact file path so the user can
   fix it manually rather than have our merge layer compound the
   damage.

All three failures surface as explicit messages and exit 1; the binary
upgrade itself has already happened and the two refresh commands are
idempotent, so the user can always re-run them by hand afterwards.

## What it trusts

`trs upgrade` asks GitHub for the latest release and runs the installer **of
that release**, read from its tag on GitHub, and not the one on usetrs.dev,
which is whatever is in `main`. The installer downloads the archive of the same
release and checks it against that release's `SHA256SUMS` before it replaces
anything. So the chain is GitHub, the tag and the release; the site and its
domain are not part of it. Through npm, it installs that exact version and npm
checks the integrity of each package.

`SHA256SUMS` is published next to the archives: it catches a broken or swapped
download, not someone who can publish releases.

## Detection logic

`trs upgrade` reads the running binary's path from
`std::env::current_exe()` and matches it against known install
locations:

| Path pattern | Channel | Upgrade command |
|---|---|---|
| `**/node_modules/@dpeluche/trs/**` | npm | `npm install -g @dpeluche/trs@<latest>` |
| `$HOME/.local/bin/trs`, `$HOME/.trs/bin/trs`, `$HOME/bin/trs` | curl\|sh | the `install.sh` of the latest release, into the folder of the trs that runs |
| `$CARGO_HOME/bin/trs` or `$HOME/.cargo/bin/trs` | cargo | built from source, rebuild with `cargo install --path . --force` from a clone |
| `/opt/homebrew/**`, `/usr/local/Cellar/**` | Homebrew | **not auto-upgradable yet**, tap not published |
| anything else | unknown | prints all manual options |

On Windows `$HOME` is `%USERPROFILE%`. `trs upgrade` finds the channel there and
prints the command (the `install.ps1` of the latest release, or npm's), but
does not run it: Windows does not replace a program while it runs.

Supported channels run the actual upgrade shell command for you.
Unsupported channels print the manual command you need to run, 
better than silently doing nothing.

## Why detection is path-based

It's the one signal every channel leaves consistently: each channel
writes the binary to a well-known location, and the kernel tells us
which path we're executing from. We don't need to parse package
managers, inspect lock files, or rely on environment variables.

The trade-off: if you move the binary or symlink it somewhere weird,
detection fails. In that case `trs upgrade` falls back to listing
every install option and lets you pick.

## Confirmation prompt

By default, `trs upgrade` asks before running anything destructive:

```
trs upgrade

  current binary: /Users/you/.local/bin/trs
  current version: 0.14.4
  latest release:  0.14.5
  detected method: curl|sh installer

Will run:
  curl -fsSL https://raw.githubusercontent.com/dPeluChe/trs/v0.14.5/docs/install.sh | TRS_VERSION=v0.14.5 TRS_INSTALL_DIR='/Users/you/.local/bin' sh

Proceed? [y/N]
```

Pass `-y` / `--yes` to skip the prompt. Pass `--check` to see what
would run without executing.

## New version notice

When you run `trs --version` or `trs doctor` in a terminal, trs checks
GitHub's latest release at most once a day and prints one line when it
is newer than yours:

```
trs 0.11.1 is available (you have 0.11.0): trs upgrade
```

The check is one request to `api.github.com` (User-Agent `trs/<version>`,
nothing else sent), with a 2 s timeout, cached in
`~/.trs/update-check.json`. It never runs when the output is captured, so
agents, pipes and scripts never see the line or wait on the network, and
it is off when `CI` is set. Set `TRS_NO_UPDATE_CHECK=1` to turn it off.
`trs upgrade --check` always asks GitHub and shows the latest release.

## Roadmap

Homebrew tap: low priority (npm + curl covers most users), tracked in
[`docs/roadmap/TASK_TODO.md`](../roadmap/TASK_TODO.md) under "After 1.0".

## What happens after a successful upgrade

The shell command runs to completion, which typically:

- npm: downloads the new package + platform binary, overwrites the
  shim.
- curl|sh: fetches the latest release archive, verifies it,
  overwrites the binary in place.

After either, you may need to **restart open shells** for the new
binary to become active (the old binary stays loaded in the current
process's memory). New shells will see the updated version.

Verify:

```bash
trs --version
```

## Interaction with hooks

Upgrading the binary doesn't change your hook configurations, those
live in `~/.claude/`, `~/.gemini/`, etc., and point at the binary by
name (`trs rewrite`). The hook calls `trs` in PATH, which resolves
to the just-upgraded binary on the next shell invocation.

If a release ships improvements to the hook templates themselves
(not just the binary), re-run `trs init --all --global --force` to
refresh them. See [`trs init`](init.md#refreshing-hooks).

## See also

- [`trs doctor`](doctor.md): confirms the upgrade worked and the
  new binary is healthy.
- [`trs init`](init.md): once upgraded, may want `--force` to
  refresh hook templates if a new release changed them.
- [Install instructions in the README](../../README.md#install), 
  authoritative list of supported install channels.
