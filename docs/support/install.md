# Installing trs

Four install channels. All of them ship the same native binary
(~7-10 MB, zero runtime deps, ~4 ms startup). Pick whichever fits your
existing toolchain.

## Quick list

| Channel | One-liner |
|---|---|
| curl / sh | `curl -fsSL https://usetrs.dev/install.sh \| sh` |
| PowerShell | `irm https://usetrs.dev/install.ps1 \| iex` |
| npm | `npm install -g @dpeluche/trs` |
| Prebuilt binary | [GitHub Releases](https://github.com/dPeluChe/trs/releases) |

The `curl|sh` and `irm|iex` scripts are the recommended default: they
detect arch, download the right prebuilt binary, place it in
`~/.local/bin/` (or `$USERPROFILE\.local\bin\` on Windows). If that dir is
not in PATH, the Windows script adds it and the macOS/Linux script prints the
line to add.

Both scripts check the binary against the `SHA256SUMS` of its release before they
install it. When the sums do not match, or cannot be downloaded, they stop and the
trs you had stays as it was. Only releases before v0.6.3 install without that check,
with a warning: they have no `SHA256SUMS`.

The sums are published next to the binaries, so they catch a bad download and not
a changed release. From v0.14.4 each binary is also signed by the workflow that built
it. To check the one the script installed, with the [GitHub CLI](https://cli.github.com)
(for npm it is `npm audit signatures`):

```bash
gh attestation verify "$(command -v trs)" -R dPeluChe/trs
```

## Platform support

| OS | Arch | How it's shipped |
|---|---|---|
| macOS | arm64 (Apple Silicon) | prebuilt binary + npm |
| macOS | x64 (Intel) | prebuilt binary + npm |
| Linux | x64 | prebuilt binary + npm, static: any distro, Alpine included |
| Linux | arm64 | prebuilt binary + npm, static: any distro, Alpine included |
| Windows | x64 | prebuilt binary + npm |

## Prebuilt binaries: manual install

If you prefer to pick the file yourself:

1. Go to <https://github.com/dPeluChe/trs/releases/latest>.
2. Download the asset matching your platform: `trs-darwin-arm64`,
   `trs-darwin-x64`, `trs-linux-arm64`, `trs-linux-x64`, or
   `trs-windows-x64.exe`.
3. Make it executable (`chmod +x trs-*` on Unix) and place it
   somewhere in your `PATH`. `~/.local/bin` is the convention.

Verify the install with:

```bash
trs --version
trs doctor          # full health check
```

## Pinning a specific version

Set `TRS_VERSION` for the installer (after the pipe, so `sh` gets it) to pin
rather than taking the latest release:

```bash
curl -fsSL https://usetrs.dev/install.sh | TRS_VERSION=v0.14.3 sh
```

For Windows:

```powershell
$env:TRS_VERSION = 'v0.14.3'
irm https://usetrs.dev/install.ps1 | iex
```

For npm, use the standard tag syntax:

```bash
npm install -g @dpeluche/trs@0.14.3
```

## Custom install directory

The `curl|sh` script picks `~/.local/bin` by default (XDG convention,
already in `PATH` on most modern shells). Override with
`TRS_INSTALL_DIR`:

```bash
curl -fsSL https://usetrs.dev/install.sh | TRS_INSTALL_DIR=/opt/trs sh
```

On Windows:

```powershell
$env:TRS_INSTALL_DIR = 'C:\tools\trs'
irm https://usetrs.dev/install.ps1 | iex
```

If the install dir isn't already in `PATH`, the Windows installer adds it to
your user `PATH` (`TRS_NO_MODIFY_PATH=1` skips that). On macOS and Linux it
never edits your shell files: it prints the line to add.

## Upgrading

```bash
trs upgrade --check    # show what would run (detects install channel)
trs upgrade            # perform the upgrade
trs upgrade --binary-only   # skip the hooks / output-saver refresh
```

`trs upgrade` auto-detects which channel installed the running binary
(via `current_exe()` path matching) and re-runs the matching install
command. See [`docs/features/upgrade.md`](../features/upgrade.md) for
the detection table, pre-refresh guards, and caveats for
source builds and Homebrew installs (not auto-upgradable).

**Upgrading from a very old install:** since v0.12.1 trs no longer cleans up
installs older than v0.7.0 (the `TARS CLI` rules marker and the Antigravity
hooks from v0.6.4 and v0.6.5), and `trs init codex` installs the hook without
checking the codex-cli version (it needs 0.134 or newer). If you are on one of
those, upgrade to v0.12.0 and run `trs init` once before going further, or
upgrade codex-cli.

## Shadowed installs (multi-channel)

If you install through two channels (npm *and* curl for example), the
one that appears first in `PATH` wins silently. `trs doctor` flags
duplicates explicitly:

```
WARN PATH  multiple trs binaries found
           active:    /Users/you/.local/bin/trs
           shadowed:  /Users/you/.nvm/.../node_modules/.bin/trs
           2 trs binaries in PATH, the first one wins
```

Fix by uninstalling the duplicate (`npm uninstall -g @dpeluche/trs`
or similar) or reordering `PATH`.

## Uninstall

| Channel | Command |
|---|---|
| curl / sh | `rm ~/.local/bin/trs` (or whichever `TRS_INSTALL_DIR` you used) |
| PowerShell | `Remove-Item $env:USERPROFILE\.local\bin\trs.exe` |
| npm | `npm uninstall -g @dpeluche/trs` |
| built from source | `cargo uninstall trs-cli` |

Remove what trs wrote in your agents' configs before you uninstall the binary:

```bash
trs uninstall --all             # hooks, plugins, rules and output-saver, every agent
```

These can also be done manually: the integration files live under
`~/.claude/`, `~/.gemini/`, `~/.cursor/`, etc. Grep for `trs` in
`settings.json` / `hooks.json` to find any leftovers.

## Troubleshooting

- **`trs: command not found` after install**: on macOS and Linux, add the
  `export PATH=...` line the installer printed to your shell profile
  (`~/.zshrc`, `~/.bashrc`). Then open a new terminal; on Windows that is
  enough.
- **Permission denied writing to `~/.local/bin`**: the dir doesn't
  exist or isn't writable. `mkdir -p ~/.local/bin` and retry.
- **Windows PATH not updating**: check `Get-Command trs` and confirm
  the install dir appears in `$env:Path`. The installer uses
  `SetEnvironmentVariable('Path', …, 'User')` which persists for new
  shells but leaves the current process's env untouched.
- **Still stuck?** Run `trs debug-info -o trs-debug.txt` and paste the
  file contents into a GitHub issue, the report bundles version,
  platform, doctor checks, and recent logs.
