<p align="center">
  <strong>trs</strong>: <strong>T</strong>oken-<strong>R</strong>educing <strong>S</strong>hell · terminal compression for AI agents
</p>

<p align="center">
  <a href="https://usetrs.dev"><strong>usetrs.dev</strong></a> ·
  <a href="https://github.com/dPeluChe/trs">GitHub</a> ·
  <a href="https://www.npmjs.com/package/@dpeluche/trs">npm</a> ·
  <a href="README.es.md">Español</a>
</p>

<p align="center">
  <a href="https://github.com/dPeluChe/trs/actions"><img src="https://github.com/dPeluChe/trs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/dPeluChe/trs/releases"><img src="https://img.shields.io/github/v/release/dPeluChe/trs" alt="Release"></a>
  <a href="https://www.npmjs.com/package/@dpeluche/trs"><img src="https://img.shields.io/npm/v/@dpeluche/trs" alt="npm"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License"></a>
</p>

<p align="center">
  <a href="#what-is-trs">What</a> ·
  <a href="#install">Install</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#supported-ai-agents">Agents</a> ·
  <a href="#supported-commands">Commands</a> ·
  <a href="#built-in-trs-tools">Built-in</a> ·
  <a href="#project-digest">Digest</a> ·
  <a href="#why">Why</a>
</p>

---

## What is trs

Prefix any command with `trs` (or let `trs init` wire it into your AI tool for you). The binary spawns your command, parses the output, and emits a compact version built for both humans and LLMs.

```bash
$ trs git status
main [ahead 1]
unstaged (3):
  M src/main.rs
  M src/lib.rs
  A src/new.rs
# 1.4 KB → 336 B (76% reduction)

$ trs cargo test
cargo test: ok (2548 passed, 3 ignored, 98 suites, 13.83s)
# 164 KB → 127 B (99% reduction)

$ trs cargo clippy
lint: 102 issues in 39 files
src/main.rs (3):
  W unused_import 8:23
  W redundant_closure 44:30
  W dead_code 112:8
# 55 KB → 5.5 KB (90% reduction)
```

Commands without a dedicated parser get whitespace and ANSI cleanup, which saves little on its own (2-16% on real traffic); `trs stats --coverage` shows which commands deserve a parser.

## Install

Single native binary: **macOS (arm64/x64), Linux (arm64/x64), Windows (x64)**.

```bash
# macOS / Linux
curl -fsSL https://usetrs.dev/install.sh | sh

# npm (all platforms)
npm install -g @dpeluche/trs

# Windows (PowerShell)
irm https://usetrs.dev/install.ps1 | iex
```

[Full install options: prebuilt binaries, version pinning, custom install dirs, troubleshooting →](docs/support/install.md)

### Upgrading

```bash
trs upgrade --check    # show what would run (auto-detects channel)
trs upgrade            # upgrade binary + refresh hooks
trs doctor             # verify the install is healthy
```

See [`docs/features/upgrade.md`](docs/features/upgrade.md) and [`docs/features/doctor.md`](docs/features/doctor.md).

## Quick start

```bash
# 1. Wire hooks into every detected AI agent (the main path)
trs init --all --global
trs init --all --global --dry-run  # preview without writing

# 2. See your savings
trs stats                          # dashboard
trs stats --by-agent               # breakdown per AI agent
trs stats --by-category            # what agents run: read, search, git, build...
trs stats --reads                  # which files they open, and how often
trs stats -n 30                    # custom row limit
trs doctor --context               # MCP servers and skills you load and never use

# 3. Walk back when you want: symmetric removal
trs uninstall                      # interactive
trs uninstall --all --yes          # scripted
```

[Full `trs uninstall` reference →](docs/features/uninstall.md)

## Supported AI agents

Eighteen agents supported end-to-end. Programmatic hook for Claude Code, Gemini CLI, Grok Build app (formerly Cursor), OpenCode, Kilo Code, Pi Coding Agent, Factory Droid, VS Code Copilot and Copilot CLI (one shared hook), Devin CLI, Codex CLI (≥ 0.134, rules fallback below), and, unverified on real binaries, Trae and Mistral Vibe; plugin template for OpenClaw and Hermes. Rules file only for Antigravity IDE, Antigravity CLI, Devin Desktop (ex-Windsurf), and Zed (Agent Panel).

| Agent | Install method | Input hook | Output-saver | Attribution |
|---|---|---|---|---|
| Claude Code · Gemini CLI · Grok Build app | programmatic hook | ✓ | ✓ | `claude` / `gemini` / `cursor` |
| OpenCode · Kilo Code | plugin template | ✓ | ✓ | `opencode` / `kilo` |
| Pi Coding Agent | programmatic hook (extension) | ✓ | — | `pi` |
| Factory Droid | programmatic hook | ✓ | ✓ | `droid` |
| VS Code Copilot / Copilot CLI | programmatic hook | ✓ | ✓ | `vscode` / `copilot-cli` |
| OpenClaw · Hermes | plugin template | ✓ | ✓ (OpenClaw only) | `openclaw` / `hermes` |
| Codex CLI | programmatic hook (≥ 0.134), rules fallback | ✓ | ✓ | `codex` (fallback `(untagged)`) |
| Antigravity IDE · Antigravity CLI (`agy`) | rules file ([see notes](docs/development/antigravity-hooks-research.md)) | — | ✓ | `antigravity` (env fallback) |
| Devin Desktop (ex-Windsurf) | rules file only | — | ✓ | `(untagged)` |
| Devin CLI | programmatic hook | ✓ | — | `devin-cli` |
| Trae · Mistral Vibe | programmatic hook (unverified) | ✓ | — | `trae` / `vibe` |
| Zed (Agent Panel) | rules file only (`AGENTS.md`) | — | — | `(untagged)`; ACP external agents show their own label |

[Full compatibility matrix, caveats, and per-agent config paths →](docs/support/agents.md)

Running several agents at once? [Exegol](https://github.com/dPeluChe/exegol), our
desktop app, puts Claude Code, Codex, Gemini, OpenCode and more side by side in one
window. trs works inside each of its terminals.

### Standalone (optional)

You can also call trs directly without the hooks wired: handy for scripts, CI, or trying it out before committing to the init flow:

```bash
trs git status
trs cargo test
trs git status --json              # structured JSON
trs --json git status              # flags work anywhere
git status | trs parse git-status  # pipe syntax too
```

## Supported commands

| Category | Tools with dedicated parsers |
|---|---|
| VCS | `git` (status, diff, log, branch, push, pull, fetch, show, stash, grep) |
| Rust | `cargo` (build, check, test, clippy, fmt, install) |
| JS/TS | `npm`, `pnpm`, `yarn`, `bun`, `npx`, `pnpm dlx` |
| Python | `pytest`, `pip`, `uv`, `python3 -m <mod>` routing |
| Go | `go` (test, build) |
| Tests | `pytest`, `jest`, `vitest` (full runner parsing) |
| Linters | `eslint`, `biome`, `ruff`, `pylint`, `golangci-lint`, `cargo clippy`, `tsc` |
| Files | `ls` (+ `eza`, `lsd`, `exa`), `find` (+ `fd`), `grep` (+ `rg`, `ag`, `ack`), `tree`, `tail`; `cat`, `head` and `sed` print exactly what they read |
| Containers | `docker` (ps, logs, build) |
| GitHub | `gh` (pr list, pr view, issue list, run list + `gh api`) |
| System | `ps`, `env`, `wc`, `brew`, `curl`, `wget` |

Plus **chain-aware rewrite** (`cd X && cargo test`), **env-prefix preservation** (`RUSTFLAGS=x cargo build`), and **pipe syntax** (`cmd | trs parse …`).

### What the hook never changes

The hook only inserts `trs` in front of a command; it never edits the command itself. Every rewrite is checked: if it would change anything beyond that, it is dropped and the command runs exactly as written. Some commands always run untouched:

- shell builtins that set state (`cd`, `export`, `read`, `declare`, `eval`, …)
- destructive commands (`rm`, `mv`, `chmod`, `sudo`, `git reset --hard`, `find -delete`, …)
- interactive programs (`vim`, `less`, `top`, `ssh`, a bare `python3`)
- programs named like a trs subcommand (`diff`, `tail`, …)

This came from a real incident: a rewrite bug in 0.10.4 turned a cleanup into `rm -rf /*`. [What happened and what prevents it →](docs/development/incidents/2026-11-29-rewrite-rm-rf.md)

[Full command reference with subcommands and examples →](docs/support/commands.md)

## Built-in trs tools

Native commands: no external binary behind them.

```bash
trs json              # jq-lite query engine (-q '.users[].name')
trs read              # file reader (-l minimal / -l aggressive)
trs search            # ripgrep-powered content search
trs replace           # ripgrep-powered replace (--dry-run)
trs err               # error filter (only errors/warnings)
trs tail              # log tail with --errors
trs clean             # ANSI / whitespace / dedup cleanup
trs html2md           # HTML → Markdown
trs find              # compact find (--gitignore skips ignored files)
trs is-clean          # repo clean check (exit code)
trs raw               # passthrough, still tracked in stats
trs stats             # savings dashboard
trs debug-info        # bundle version + doctor + logs for bug reports
```

## Project digest

`trs ingest` walks a repo and emits a compact Markdown digest (structure + key files + signatures), ready to paste into any AI agent's context. Budget-aware, staleness-aware, incremental.

```bash
trs ingest                     # writes digest, prints path
trs ingest --budget 128k       # fit to token budget (signatures first)
trs ingest --changed           # only uncommitted files
trs ingest --since-last        # incremental since last ingest
trs ingest --deps              # dependency graph only
trs ingest --fresh             # reuse cached digest if HEAD unchanged
trs ingest --list              # saved digests + HEAD sha + stale markers
```

[Full `trs ingest` reference →](docs/features/ingest.md) · [Live example: trs ingesting itself →](docs/development/codebase-digest.md)

## Output saver

trs compresses what agents **see** via `trs rewrite`. `trs output-saver` closes the symmetric gap: installs a compact rules block into each agent's global config for what agents **emit**: answer concisely, check that a path or function exists before naming it, keep code comments short. It is small on purpose: [no longer block beat one line](docs/development/output-cost-findings.md) in pre-registered tests.

```bash
trs output-saver               # read-only scan
trs output-saver --install     # install on detected agents
trs uninstall --output-saver   # remove the block from every agent
```

Fourteen agents supported, including the Grok Build CLI, Kiro and OpenClaw (Antigravity IDE + CLI share Gemini's `~/.gemini/GEMINI.md` import). [Full `trs output-saver` reference →](docs/features/output-saver.md)

## Output formats

Every command supports six output formats:

```bash
trs git status                 # compact (default, humans + agents)
trs git status --json          # structured JSON
trs git status --csv           # CSV with headers
trs git status --tsv           # tab-separated
trs git status --agent         # same as compact for most commands
trs git status --raw           # plain list, no headings
```

For a command's untouched output use `trs raw <cmd>`.

[Full format reference with side-by-side examples →](docs/features/formats.md)

Why not YAML, TOON or text rendered as images for fewer tokens? [What we read and why →](docs/development/benchmarks/README.md#other-approaches-images-and-token-oriented-formats)

## Why

<details>
<summary>The honest backstory behind trs.</summary>

Token pricing kept climbing. Every `git status`, `cargo test`, and `ls -la` the agent rendered into its context cost real money, and the signal-to-noise ratio on those commands was painfully low. I started writing small tools while working with the ITERIS team to reduce what the agent actually had to read.

Along the way I came across [**rtk**](https://github.com/rtk-ai/rtk) (Rust Token Killer). By then my tools had been evolving on their own, so I faced the honest choice: migrate to rtk and drop what I'd built, or continue and publish my own take. I chose to continue, and trs kept iterating and expanding as I learned more about where tokens actually burn.

Input hooks turned out to be only part of the job. trs grew into four complementary tools:

- [`trs rewrite`](docs/features/init.md): input compression on every AI-agent tool call.
- [`trs output-saver`](docs/features/output-saver.md): rules block that shortens replies coming back from the agent.
- [`trs audit-docs`](docs/features/audit-docs.md): finds bloat, duplicates, and dead imports in the instruction files every session re-loads.
- [`trs ingest`](docs/features/ingest.md): budget-aware, LLM-ready digest of a whole repo.

</details>

## From source (development)

Prefer the prebuilt install paths above unless you're contributing. For a source checkout:

```bash
git clone https://github.com/dPeluChe/trs.git
cd trs

# Build + install into ~/.cargo/bin/
cargo install --path .

# Dev loop
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
cargo run -- git status        # run locally against the workspace
```

## For contributors

| Link | Topic |
|---|---|
| **[Contributing guide →](CONTRIBUTING.md)** | Code style, review process, PR checklist |
| **[Architecture overview →](AGENTS.md)** | File map and module responsibilities |
| **[Development internals →](docs/development/)** | Agent wire formats, benchmarks, safety guarantees |
| **[End-to-end design →](docs/ARCHITECTURE.md)** | How trs works end to end, module map, design decisions |
| **[Conventions →](docs/CONVENTIONS.md)** | Code, test, error-handling and commit rules |
| **[Roadmap →](docs/roadmap/TASK_TODO.md)** | Active items and planned work |
| **[Codebase digest →](docs/development/codebase-digest.md)** | Auto-generated project map for agents |
| **[Brand →](docs/brand/README.md)** | Logo, color, type, and voice |

## License

MIT

---

<p align="center">
  A personal project by <a href="https://dpeluche.dev"><strong>Antonio Martínez (@dPeluChe)</strong></a> · Used by the <a href="https://www.iteris.tech"><strong>ITERIS team</strong></a>
</p>
