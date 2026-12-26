# trs: Roadmap

Binary: `trs` | Language: Rust | Status: **Active development**

---

## Audit, 25 Dec 2026

Found by a read-only audit of `b9c0af8` (0.12.2); nothing was fixed, and lines refer to that day. The more
than 40 parsers of `src/router/handlers/parse/` were only tried from the outside.

### Bugs

- [ ] **BUG-17: a push that went out reads "pushed (up to date)", and a pull hides its conflict**:
      `src/classifier_transfer.rs:44` takes any line with "up to date", such as a pre-push hook that prints
      "lockfile is up to date", as git's own. It also drops `CONFLICT`, `! [rejected]` and `hint:` lines. Reproduced.
      Fix: ask for git's exact line and no `a..b` line; when the exit code is not 0, print the output as it came.
      Done when: a test has each of the three cases (push with that hook, conflict, rejected push).
- [ ] **BUG-18: trs takes flags away from the program it runs**: `src/classifier_args.rs:300-360` removes `--json`,
      `--csv`, `--tsv`, `--agent`, `--compact`, `--raw` and `--stats` when the command is not in its table.
      `python3 x.py --json` receives nothing, and `curl --json '{}' URL` takes the body for an address. Reproduced;
      almost no real cases in the calls reviewed. Fix: read those flags only before the command (`trs --json cmd`).
      It breaks `trs git status --json`, so it needs a line in the changelog.
      Done when: a child outside the table receives its arguments untouched.
- [ ] **BUG-18: an output over 1 MB can end in exit 101**: `src/tee_output.rs:60` cuts the text by bytes and panics
      when the cut lands inside a character, whatever the real exit code was. The saved file also keeps the start and
      loses the end, where the error usually is. Reproduced with 1.2 MB of `ñ`; 6 of 20,641 runs passed 1 MB.
      Fix: cut at a character boundary, keep both ends, and never let a failed save change the exit code.
      Done when: a 1.2 MB non-ASCII output keeps the child's code and its last line.
- [ ] **T4: content disappears without a notice**: `src/exec_pipeline.rs:335` collapses leading indentation, so YAML
      or Python printed by a script cannot be copied; `ls -l` loses permissions and dates, so `0600` and `0755` look
      the same; `gh api` loses `url` and `node_id`; `npm run build` with a `WARNING` line says "0 warnings".
      Reproduced. Fix: keep the leading indentation, the permissions and the date; name the omitted fields; never
      give a count that was not made. Done when: a test covers each one, and what is left out is announced.
- [ ] **T5: a background command prints nothing until it ends, and outlives trs**: `src/classifier_exec.rs:24` waits for the
      whole output, and stopping trs leaves the child running (reproduced). Fix: do not rewrite a call that comes with
      `run_in_background`; pass the stop signal to the child. Done when: stopping trs ends its child too.
- [ ] **T2: inside Claude Code, a wrapped `grep` or `find` is another program**: there both are shell functions a
      child process cannot see, so `grep -P` fails and `grep -r` stops respecting `.gitignore`. Fix: leave them
      alone for that agent, as `src/rewrite_guard.rs:16-31` does with `echo` and `type`. Done when: the hook returns both
      unchanged there and still wraps them elsewhere.
- [ ] **Two small ones**: `src/rewrite_decide.rs:171` looks for `-n ` anywhere, so
      `git commit -m "sort -n order"` is stopped as if it skipped the hooks. `log_bypass` (`src/tracker.rs:313`)
      should apply the same redaction as `log_run`. Done when: each has a test.

### CI

- [ ] **P2-1: every PR pays for a release build no test uses**: the "Build" step of `.github/workflows/ci.yml` runs
      `cargo build --release` with LTO: 182 s on Windows, 184 on macOS, 110 on Linux. Fix: run it only on push to
      `main`. An error that only shows in release would be seen there and not in the PR.
      Done when: the slowest job of a PR drops from 328 s to about 146 s (estimated).
- [ ] **P0-13: limits and fixed versions**: no job of `ci.yml` or `release.yml` sets `timeout-minutes`. The three
      third-party actions of `release.yml` (`:63,122,158`) follow a tag that can move, and should be fixed to a
      commit because that workflow publishes. `clippy -D warnings` runs on a floating `stable`, so a new Rust can turn
      an unrelated PR red. Done when: every job has a limit, those actions name a SHA, and the Rust version is in a file.
- [ ] **P0-5: local builds and tests take every core** (low priority): `.cargo/config.toml` only sets `TRS_HOME`.
      Several agents on one machine compete. Fix: document `CARGO_BUILD_JOBS` and `RUST_TEST_THREADS` for that case,
      without touching CI. Done when: the contributing guide says it.

### Confirm before touching

- [ ] **Not proved**: whether `[trs] unchanged` can point at an output the agent no longer has
      (`src/repeat_output.rs:15` only forgets on `compact_boundary`), and whether two sessions that run the same command
      in the same second write the same tee file. Done when: each has a test or a written reason to leave it.

## Phase 1: Release & Distribution

- [x] Create first GitHub Release, v0.1.0 shipped
- [x] npm publish (`@dpeluche/trs`)
- [x] Rewrite hook: detect `cd X && git Y` chains, done in v0.5.5
- [x] Pipe/redirect first-segment rewrite, shipped in v0.5.6
- [ ] Homebrew tap (low priority, npm + curl|sh covers 99% of users)
- [-] **Publish to crates.io**: not building it. The installer, npm and release binaries cover every platform, and another channel is more to maintain.
- [ ] Shell completions (bash, zsh, fish)
- [x] Copilot hook, see Phase 3 "VSCode ecosystem"
- [x] `trs self-update` command, re-download latest binary from GitHub Releases
  **Done:** Shipped as `trs upgrade` (v0.5.8).

---

## Phase 2: New Parsers

- [-] kubectl (pods, services, deployments, logs). See the Doc-audit section
      for why it is not written yet: no cluster to capture real output from.
  **Not doing:** Not building it: same rule as the Phase 2.5 line on Flutter/Terraform/kubectl/dotnet (1 real run in history).
- [x] AWS CLI (s3 ls, ec2 describe-instances, cloudwatch)
  **Done:** Shipped in #131 (`parse/aws.rs`).
- [ ] next build / prisma generate
- [-] playwright test (E2E summaries)
  **Not doing:** Not building it: 2 real runs in history.
- [x] Maven (`mvn`, `./mvnw`): real fixtures from Maven 3.9, a multi-module reactor and Spring Boot tests
- [x] Gradle (`gradle`, `./gradlew`): failed-test messages read from the JUnit XML report
- [x] `gh run view`: done (v0.5.13): extracts title, conclusion, job counts, annotations, URL
- [x] `gh issue view`: shares the `gh pr view` parser (labeled Issue), drops the empty header fields, and reads `--comments` (PR or issue) as one `@author (role, state)` line plus body per comment. 5% to 27% fewer bytes on real views; the body is the rest.

### Improvements to existing parsers

- [ ] Check the Cursor output-saver plugin inside a running Cursor (installed by `trs output-saver`): after Developer: Reload Window, Customize → Rules should list `trs-output-saver` as Always, and an agent asked to name its rules should mention trs. Built from Cursor's docs and a staff reply, not yet seen live

- [x] `trs git status --json` after an external command printed compact text on short outputs: the size guard and the never-worse guard now step aside for an explicit --json/--csv/--tsv/--agent
- [-] Add a flag-ownership entry in `child_owns_format_flag` (classifier_args.rs) whenever a parser-backed tool turns out to define `--json`/`--raw`/`--stats`/`--csv` itself
  **Not doing:** A standing rule, not a task: keep it in mind when adding a parser.

- [x] Route by basename and real subcommand in `execute_and_parse`: `/usr/bin/git push`, `git -C dir push` and `/bin/sh -c` now take the same paths as the bare forms
- [x] `trs <cmd> | head` panicked with "Broken pipe" and exited 101; it now exits 141 silently like any tool whose reader left

- [-] Log timestamp normalization (first = t0, rest = relative delta)
  **Not doing:** Conflicts with the lossless rule in Phase 2.11: timestamps are never turned into relative time.
- [x] `git diff` full (not just --stat), reformat unified diff headers
  **Done:** Hunk parser shipped (#224, #231, #295).
- [x] **`find` with long paths**: audit shows ~48% reduction where the first path arg eats the display width. Parser could basename-collapse logged paths the way `stats --history` now does.
  **Done:** Grouped by directory with basenames (#132).
- [x] **`cargo fmt --check` diff output**: only 32% compression on failures. The unified diff block has a lot of repeat whitespace we could collapse.
  **Done:** Diff blocks folded to "N files (k diffs)" (#78).
- [x] **`xcodebuild`**: the 13.9% came from April-July runs, when trs logged exactly half the bytes of every build. Since 2026-09, 22 of the 26 real runs in the history cut 90% or more (the rest are `-version` and other tiny runs), and a real IdeaBooks simulator build on 2026-11-22 went from 159,642 bytes to 55 (`build: ok`, `** BUILD SUCCEEDED **`), with no error or warning dropped. The one `warning:` line in it is appintentsmetadataprocessor's "Metadata extraction skipped", which Xcode does not count either. No code change.
- [-] **`uv run`**: no gap, checked 2026-11-28. `uv run pytest` already saves
  87-99%, `uv run ruff` is routed to the lint parser and its real runs are tiny,
  and `uv run python -c` (7% of `uv run` calls) prints arbitrary script output,
  so it stays passthrough.
- [-] **`awk` / `sed`**, 0-3% compression. Decision: these print arbitrary user data; compressing would risk corrupting what the agent asked for. Leave as passthrough; `TRS_SKIP=1` is the escape hatch.
  **Not doing:** Decision recorded: passthrough.

---

## Phase 2.5: Ideas from competitor analysis

- [x] **Credential preservation scan**: shipped in v0.5.7
- [x] **Multilingual error keywords**: shipped in v0.5.7 (10 locales)
- [x] **Fail-open on errors**: shipped in v0.5.7
- [x] **10% ratio gate**: shipped in v0.5.10
- [x] **Lint rule grouping**: shipped in v0.5.8+, extended with `tsc` in v0.5.10
- [-] **Read caching**: not building it. Same command with same output is 0.04% of tool output, and sed ranges already seen 0.15% at most (40 days, deduplicated by tool-use id; see benchmarks/README.md). A cache would also lie after compaction.
- [-] **New parsers for Flutter, Terraform, kubectl, dotnet**: not building them: the author does not run these tools, so nothing here can be measured or verified. Reopen with a real user.
- [x] **Diff indent**: compact diffs no longer indent change lines or the omitted-lines marker. Measured on three real merged diffs: 3.5% to 4.1% fewer bytes, nothing dropped.
- [x] **stderr policy through `timeout` and `bash -c`** (fixed in #308: `stderr_owner` unwraps the same wrappers as `classify_command`; follow-up: `strip_wrappers` in rewrite_permissions does not unwrap `timeout` on Windows, so the two still differ there): `timeout 300 cargo build` does not merge stderr; `stderr_owner` covers runners only.
- [ ] **`grep` on one file with `key:value` lines**: only on `trs parse grep` fed from a pipe (`grep v kv.txt | trs parse grep` reports `total: 3 files`). `trs grep` knows the file from argv and prints it right (re-checked 2026-11-28).
- [ ] **`--json` on unread test output**: test runners keep the empty parsed shape on purpose; decide whether that contract changes.
- [ ] **Docs auditor extensions**: recommend section-level split points; detect CLAUDE.md content duplicating README.md; SQL detection in language-less fences.
- [-] **SQLite metrics** (consider): replace JSONL tracker with SQLite WAL for trending queries.
  **Not doing:** Duplicate of the Phase 4 SQLite item.

---

## Phase 2.9: Sweep of the learn repos, 2026-11-03

Source: the 11 repos tagged `trs` in spark (`spark tag list trs`, all pulled 2026-11-03), the
TokenEconomizer paper (arXiv 2610.22732) and one gist on Claude Code background cost. Every figure
from those projects is their own claim, unverified. Items marked "verified" were reproduced here.
Do not name those projects in commits, docs or the changelog when shipping these (say "a similar tool").

### P1: bugs, fix first (target v0.8.11)

- [x] **Plugin templates break pipes** (verified): `ls -la /usr | wc -l` gives 12, `trs ls -la /usr | wc -l` gives 10. The OpenCode, Kilo, Hermes and the other plugin templates in `src/init_templates_plugins.rs` (lines 23, 39, 59, 83, 114, 149) prepend `trs ` to every command and skip only `trs `, `cd ` and `TRS_AGENT=`. The Claude path honours the #162 invariant (pipes, redirects and captures are never rewritten, `rewrite_decide.rs`); the plugins do not. Preferred fix: the plugin asks `trs rewrite` for the decision so the rule lives in one place; test: every template against `trs rewrite` on a list of pipes, redirects, `$(...)`, backticks and `&&` chains. Fixed: every script plugin now asks `trs rewrite`; `tests/cli_plugin_templates.rs`, `trs doctor` flags old copies.
- [x] **Unconditional `permissionDecision: "allow"`** (verified emitted for `rm -rf`, `git push origin main`, `git branch -D`, `kubectl delete pod`; `src/rewrite.rs:233`, also Gemini `decision` and Cursor `permission`). Two similar tools fixed the same thing as a security bug: auto-approve only when the user already has an explicit allow rule, otherwise rewrite and leave the prompt to the agent. FIRST verify in real Claude Code how a hook `allow` orders against ask/deny rules and whether `updatedInput` works without a decision. Codex needs `allow` (`src/codex.rs`), keep it there. Medium risk: a prompt may appear where the user had none. Fixed for Claude Code (`src/rewrite_permissions.rs`): checked on a real Claude Code that rules match the REWRITTEN command and a hook allow overrides deny/ask. Per-agent gates done for Codex, Droid, Gemini, Devin, Cursor, OpenCode 2.x, Kilo/1.x, Pi (see `agent-integrations.md` "Permissions per agent"); Copilot no longer gets an allow. Unverified: Droid live run (auth), Cursor (no binary), VS Code Copilot terminal auto-approve, Codex managed `requirements.toml`, Gemini system/admin policies, Devin org rules and dangerous mode, OpenCode 1.x config shape. Optional (P3): drive Antigravity agy 1.4.12's own `hooks.json` (`decision`/`overwrite`) instead of the rules file.
- [x] **Skip `git` rewrite when cwd is under `<repo>/.claude/worktrees/*`** (confirmed with `trs rewrite`): Claude's worktree guard rejects `trs git ...` as "cannot be shown not to be git". Two similar tools shipped the same fix. Land in `rewrite_decide.rs`. Fixed in `rewrite.rs` (`git_in_claude_worktree`).
- [x] **`-h` / `--help` passthrough audit**: a similar tool returned its own usage at exit 0 for `grep -h` and the agent read it as matches. No tests for `trs grep -h`, `trs ls -h`, `trs tree -h`. Land in `classifier_args.rs`. Fixed: `classifier_args::is_help_request` gates the classifier and the hook; `-h` stays an option for ls, grep, du, df, free, sort, tree.
- [x] **Commands inside a trailing `# comment` are rewritten** (`echo a # x && git status` becomes `... trs git status`). Harmless at run time, but rewrite and deny matching should ignore commented-out text. Fixed in `rewrite_decide.rs` (`comment_start`).

### P2: small and cheap

- [x] **Tier-3 passthrough keeps only the head**: now head + tail + error lines (`src/passthrough_cut.rs`).
- [x] **Runtime anchor guard** (`src/anchor_guard.rs`, points at the saved raw output instead of falling back): when a cut is 90% or more and fewer than 70% of the anchors survive (paths, file:line, hashes, error lines; extraction exists in `docs/development/benchmarks/truth.py`), fall back to the original or add the tee path. Targets the `git show --stat` row (91% cut, 67% anchors). Gate by size to limit latency.
- [x] **`trs stats`** (failed and oversized runs are left out, `ok` field in the history; recall: `ptr` field plus a line counting shell reads of `tee/*.log`, `src/pointer_recall.rs`; reads through an agent's own file tool are not visible): leave rows above ~30,000 chars out of the headline (the agent never saw the rest of them), leave failed runs out of the percentages (the known "100% saved" defect), and add a recall rate (a later read of a `[trs] full output:` path). Also check that `stats`, `--by-agent`, the reports and the site claims share one computation.
- [x] **Atomic writes (no lock; a changed file is refused) for the `AGENTS.md` / `CLAUDE.md` block injection**: a similar tool lost a 16 KB file to two concurrent `init` runs. trs has no lock or temp-file rename in the init path (`init_install*.rs`). Refuse to write if text outside the block would be lost.
- [x] **Tests** (`tests/cli_compression_ratchet.rs`; the `HashMap` in find fixed): determinism sweep (every parser fixture twice, identical bytes; check `HashMap` use in `types/fs.rs`), compression ratchet (per-fixture ratio and handler in a JSON baseline, fail on a drop over 2 points or a routing change, `tests/cli_compression_ratchet.rs`), and `must_preserve` literals on the failure fixtures.
- [x] **Token estimator** (stats prints a note that token figures are estimates): bytes/4 (`router/handlers/common.rs`) may overstate percentages by ~25% against a calibrated divisor. Measure the divisor or label the figures "est.".
- [x] **Stale doc**: `docs/support/other-token-savers.md` describes one tool as "Node-based compressor, global npm package", which is wrong.
- [x] **Hook command strings on Windows** (all are plain `trs rewrite [--caller x]`, no shell syntax; `tests/cli_hook_windows_shells.rs` runs codex, droid, vscode and devin-cli commands under cmd.exe and PowerShell on `windows-latest`, passing): check the Codex/Copilot hook commands run under PowerShell as well as cmd.exe (a similar tool had "hook exited with code 1" there).
- [ ] **Permission gates, follow-ups from the simplify, review and live checks (2026-11-04)**:
  - [x] One `AgentPolicy` table (`rewrite_gate.rs`: label, `TRS_AGENT` source, gate) instead of editing the label, gate and `TRS_AGENT` lookups per agent; the response shape stays per envelope (`HookEvent`), not per agent. A hook without `--caller` on Claude's envelope is identified by its `tool_name` (row `.tool(..)`: Bash, Execute, exec): an old Droid/Devin hook gets its own label and gate, an unknown tool is rewritten but never approved.
  - [x] JS plugins (OpenCode, Kilo): `trs rewrite --json` returns rewrite and segments in one spawn (2.x spawned twice); async `spawn` instead of `spawnSync` (hooks there are already async); the config read is cached 2 s per plugin instance. Pi and OpenClaw stay on sync `spawnSync` (their hook signatures are not verified async).
  - [x] Config roots: the seven `cfg!(test)` branches in the gates are one `rewrite_rules::reads_host_config()`. Injecting roots everywhere would make the in-crate hook tests read the developer's own config, so the integration tests (real binary, temp HOME) are the injection point.
  - [x] `trs doctor` checks the OpenClaw and Hermes plugins (stale copy, and installed but not enabled in `openclaw.json` / `config.yaml`); messages name the plugin.
  - Droid: the `--settings` flag overlay is invisible to the hook (the env overlay is read now).
  - Cursor: `ask` Shell rules had no effect on 2026.10.22; project `.cursor/cli.json` is read but not verified live; `Shell(cmd args)` is an exact match in Cursor, the gate over-matches by prefix (fails safe).
  - [~] Gemini: its own safe set is in the sandbox manager's `isKnownSafeCommand` (gemini-cli 0.63 bundle): cat cd cut echo expr false grep head id ls nl paste pwd rev seq stat tail tr true uname uniq wc which whoami numfmt tac, `sed -n`, and `git status|log|diff|show|branch` (read-only forms, no `-c`), all inside the workspace. Not verified that this set drives the approval prompt (headless run failed on OAuth), so `read_only` is unchanged: a broader trs list only loses a compression, `git branch` is the one case where trs rewrites something Gemini would not have asked about.

### P3: measure before claiming

- [x] **The "~30-40% fewer tokens" claim in `docs/features/output-saver.md` has no control arm** (A/B run 2026-11-04 on sonnet, N=5 x 8 prompts: block -237 tokens vs no instruction, -20 vs "Answer concisely." with a CI spanning zero; doc rewritten from the data. Marker counts were ~0 in every arm, so the preamble/em-dash rules had nothing to remove on this model). Three projects that measured reply-style rules found small or zero gains over a plain "be concise" instruction on current models, and output is a small share of the bill. Build an offline A/B (no block, "Answer concisely.", the trs block; N>=5; isolated `claude -p` with the block copied into the project file because `--setting-sources project` hides the global one; count markers such as preamble, closing filler, em dash) plus fidelity cases (negations, numbers, destructive-action wording). Then rewrite the claim from the data and add the caveat that per-request billing sees no benefit.
- [x] **Block size**: measured (block 2,353 bytes ~590 tokens, `~/.claude/trs.md` 3,392 bytes ~850, bytes/4 estimates); doc fixed with the cache economics, size pinned by a test.
- [~] **Comprehension check in `truth.py`** (offline half done: a buried-needle probe scores the anchors found only in the middle half of the raw output, flag BLIND; the model-in-the-loop half goes with the A/B): bury an answer in the compressed output and ask for it, so a saving that blinds the model is discarded.
- [x] **Re-run rate after compression** (`src/rerun_rate.rs`, shown by `trs stats`) (from the TokenEconomizer paper, which found fixed output compression raised cost in 12 of 30 cells): in `history.jsonl`, how often the same command is rerun right after a compressed output. Also repeated failing commands per repo, for `stats` or `doctor`. Local data only, no new hook.
- [x] **Needle preservation in the generic reducer** (the tier-3 cut, `src/passthrough_cut.rs`: unique UUID, hash or URL lines are kept after the error lines, same budget): keep lines with a rare token (UUID, hash, URL, id) when it cuts, so the agent does not rerun a narrower query. Cap it so id-dense logs still compress.
- [x] **`audit-docs`** (`src/audit_docs_volatile.rs`: only stamps that get rewritten, not every date): flag dates, "Updated:" and "As of YYYY-MM" in `CLAUDE.md` / `AGENTS.md`, they break the prompt-cache prefix (`src/audit_docs_detect.rs`).
- [x] **Output-saver rules** (decided by pre-registered tests, 2026-11-04: no rule block beat "Answer concisely." on tokens, cost, turns or correct answers, so the block shrank to 698 bytes, see `docs/development/output-cost-findings.md`; a line joins the block only with a test it passes).
- [x] **Output-saver measurement from transcripts** (`docs/development/benchmarks/transcript_output.py`; on this machine the transcripts start after the install, so it has no before data): output tokens per reply before vs after install, with a confidence interval, labelled "estimated" (`docs/features/output-saver.md` admits `stats` cannot measure the output side).

### P4: larger features, decide later

- [-] **User filters for commands without a parser**: not building them without a specific case. `.trs/filters/*.toml` with only skip, keep, on_empty, max_lines, strip_ansi and inline fixture tests, loaded only from trust-approved project dirs and never from the repo-level config for anything that changes behaviour. The generic tier saves only 2-16% today. Large. Local history is against it: without the `aws` and `strings` outliers, the largest low-saving families are `curl` (2.4% of all output, one-off payloads) and `git` and `grep`, which a project filter would not help, across 218 families. These outputs vary too much for fixed rules to cover more than a small share. Reopen when a real internal tool needs one.
- [-] **Delta for repeated test runs**: not building it. Local history (88,317 runs): test reruns within 10 minutes are 0.9% of shell output at most (excluding two one-off outliers), with a median rerun of 327 bytes, so there is little to remove, and the risk of hiding a still-failing test stays. Reopen only with data showing large repeated failure output.
- [x] **Pipeline exit-code capture** (`[hooks] pipe_status`, `src/rewrite_pipe_status.rs`, opt-in): pipefail for the last statement only, for build and test tools piped into `tail` or `grep`; output stays byte-exact. 14.6% of 99,937 agent Bash calls pipe a check, 42 of them guarded the status, and about 3.5% of all calls qualify. `| head` (20% of piped checks) stays out: SIGPIPE would report a false failure.
- [~] **Hooks for Mistral Vibe (`pre_tool` in hooks.toml) and Trae (PreToolUse `RunCommand`, omit the decision)**: done with `defer` gates and tested on payload shapes; unverified on real binaries.
- [~] **Output-saver targets** for Grok Build (`$GROK_HOME/AGENTS.md`), Kiro (`~/.kiro/steering/trs.md`, `inclusion: always`) and OpenClaw (`~/.openclaw/workspace/SOUL.md`): written and tested on files; Grok loading is confirmed on 1.0.70, Kiro and OpenClaw stay unverified. No Grok hook: it would bypass deny rules (`docs/development/agent-integrations.md`).
- [-] **Near-identical log-line templating**: not building it. Across 99,602 agent Bash results it would save 0.53% of bytes at most, in 1.14% of results, and 25% of that is `test result` lines whose counts differ on purpose. It would also fold data rows that differ only in numbers. Reopen only with data showing large repeated logs.
- [-] **Import-block collapse** for `trs read` aggressive mode: not building it. `trs read` ran 2 times in 88,918 runs, and the rewrite never reaches it.
- [ ] **PostToolUse output compression** (agents' own Read/Grep/Web tools) where the agent allows output replacement (about 8 of 20 agents in a similar tool's matrix). Different product direction; keep as a note.

- [ ] **Output-saver in long sessions**: rerun the arms on a 30+ turn task and on a weaker model, the two cases the tests did not cover; also retest the one-line control's lead on turns and cost, which was not pre-registered (`docs/development/output-cost-findings.md`).

### Do not copy

- API proxies, injected retrieve tools and cross-turn pointer dedup (trs cannot see context compaction).
- Delegating reads to a cheaper model, default-on telemetry, accounts, cloud routing.
- Long reply-rule blocks: they did not beat one line in any test.
- Persona or terse-speech modes, dictionary/abbreviation codebooks, LLM-based compressors with low fidelity.
- Per-turn re-injection hooks, dollar headlines built on estimates, headline percentages from N=1 or synthetic corpora.
- Code from non-commercial or BUSL-licensed projects: ideas only.
- The TokenEconomizer mechanisms that need session hooks trs does not install (SessionStart injection, mid-turn redirect, tool pruning). Only the history-based loop and rerun signals fit trs.

---

## Phase 2.11: Token formats and real counts, 2026-11-21

Source: two approaches outside per-command compression (context rendered as
images, token-oriented formats), read 2026-11-21; what each claims and what trs
takes is in
[`benchmarks/README.md`](../development/benchmarks/README.md#other-approaches-images-and-token-oriented-formats).
Order: measure first, then build only what the numbers support.

- [ ] **Real token counts in the benchmarks**: an opt-in mode that sends recorded
  outputs to the provider's `count_tokens` endpoint (needs an API key and network,
  so never in the runtime; trs stays offline). Compare compact, `--json`, `--tsv`
  and the grouped-path variant per command. Today the benchmarks count with
  `o200k_base` and `trs stats` with bytes/4; neither bills a Claude session.
  Joins the bytes/4 items in Phase 2.9 P2 and 2.10.
- [ ] **Characters per token per content class**: fit the ratio for JSON, logs,
  code, diffs and prose from those counts, and use it in `trs stats` instead of
  one bytes/4. Fall back to 4 when a class has too few samples or the fit is
  out of range (a wrong ratio inflates the claim; a missing one changes nothing).
- [ ] **Repeated paths**: `trs grep` / `trs search` print the full path on every
  match (`src/router/handlers/common.rs:445:12:...`); also `git status`,
  `git diff --stat` and compiler errors. A heading per file, as `rg --heading`
  prints it, loses nothing. `trs find` already groups per directory. No aliases
  or chained relative paths: the agent must rebuild the exact path to call Read.
  Measure the saving per command first.
- [ ] **Header-once table for uniform JSON arrays** in `trs json` and `trs read`
  of `.json` files (both read to understand a file, not by scripts). Nested data
  stays minified JSON, where a table loses. Never in `--json`.
- [ ] **Numbers and dates, lossless only**: a date repeated on every line said
  once, zero padding, an identical timezone suffix, `.000` milliseconds. Never
  round a value or turn a timestamp into "2h ago": that changes a fact.

Not doing:

- Text rendered as images: by the published tables the models this project
  runs (`claude-opus-5-5`, `claude-sonnet-5-5`) misread exact IDs, and they do
  it with confidence.
- Encodings such as base64 or gzip+base64: base64 is 33% larger before
  tokenizing, tokenizes worse than text, and a model cannot decompress gzip
  reliably.
- YAML or TOON in place of `--json`: scripts read it, and YAML costs more
  tokens than minified JSON.
- Pruning tokens with a small model: lossy, and a second model in the path.
- Prompt caching: each provider manages it; nothing for trs to do.

---

## Phase 2.10: Issue sweep of similar tools, 2026-11-21

Source: the public issue trackers of similar tools and adjacent projects
(open and recently closed issues). Every claim below was verified against trs
source before filing.

### Confirmed bugs to fix

- [x] **`git status` footer `contains()` drops real files.** Fixed: file
  entries parse before the prose/footer skip, so a file named like a footer
  survives in both porcelain and long formats. Regression tests in
  `test_parser_git_status.rs`.
- [x] **`git diff` strips `\r`**: fixed by flagging raw `\r` in the input
  with a `(note: carriage returns in diff; …)` line on text formats.
- [x] **Flaky/retried counts in test parsers.** pytest done: `reruns` field
  on `TestSummary`, parsed from the `N rerun` summary token and surfaced in
  compact/agent/JSON output. jest/vitest verified 2026-11-21 with real runs
  (jest@30 `retryTimes`, vitest@3 `retry`): neither emits any retry signal in
  default/verbose/json output, so there is nothing to preserve at parse level;
  the bugs seen in a similar tool were playwright/nextest, which DO print
  retry markers. The playwright parser (Phase 2) and a future nextest parser
  must keep retried≠passed.
- [x] **Plugin PATH fallback.** JS plugins (OpenCode, Kilo, Pi, OpenClaw)
  and the Hermes Python plugin now try `~/.local/bin`, `~/.cargo/bin`,
  `~/.trs/bin`, `/opt/homebrew/bin`, `/usr/local/bin` when bare `trs` is not
  on PATH, once per plugin load, and pass the binary they found as `TRS_BIN`
  so the rewritten command calls it too (a bare `trs` in the rewrite would
  fail in that same shell). JSON shell-command hooks embed the absolute
  `current_exe` path at `trs init` time when it is a known install channel
  (`upgrade::detect_install_method`, plus `/usr/local/bin` and linuxbrew);
  dev `target/` builds and unusual locations keep bare `trs`.
- [x] **Verify `ls -F/-p/-i/-s` fixtures.** Verified against real macOS
  output. `-F`/`-p` classify markers are now authoritative (an extensionless
  file with no marker is a file, `@`→symlink, `*`→file); plain `ls` keeps the
  extensionless→dir heuristic since short output cannot distinguish. `-i`/`-s`
  keep their numeric columns glued to names (lossless) with the same
  heuristic typing; documented limitation.

### Already tracked, new evidence

- [~] **Deny rules through non-prefix wrappers** (`nix develop -c rm`,
  `timeout 5 rm`): reports in similar tools confirm the class is active.
  `strip_wrappers` now unwraps `timeout [opts] DURATION cmd` (GNU semantics,
  skipped on Windows where `timeout` is a different builtin) and
  the runners `nix develop|shell -c`, `mise exec --` and `direnv exec DIR`,
  with the classifier's own argv grammar (`classifier_args`), including one
  layer of outer quotes. Still open: `env`, `nice`, `bash -c`/`sh -c`, `xargs`, `find -exec` hide
  the inner program the same way.
- [-] **Token estimator bytes/4**: a similar tool measured billed tokens at
  1.7–4.1× the bytes/4 estimate (median 0.50 of billed) on 655 real
  requests. Strengthens the "est." label plan.
  **Not doing:** Duplicate: the "est." label shipped (Phase 2.9 P2); real counts and per-class ratios are the two Phase 2.11 items.
- [ ] **Hermes plugin**: a report elsewhere says Hermes `pre_tool_call` ignores
  in-place `args` mutation. Verify trs's mutation surface live before
  claiming support (integration already pending validation).
- [-] **Homebrew tap** stays low priority: tap upkeep has a real cost
  (`conflicts_with`, untrusted-tap formula).
  **Not doing:** Duplicate of the Phase 1 Homebrew item.

### Evaluated: current behavior correct, filed for the record

- `rg -l`/`grep -l`/`--files-with-matches` → `has_unread` → raw passthrough.
  The path list is the payload for the next command; compressing it breaks
  the next step. Leave raw.
- `git merge-base`/`rev-parse`/`describe`: tiny outputs, generic fallback.
- pytest "collected 0 items" renders `no tests found` with `is_empty`; pin
  one fixture for exit-code preservation.
- An argv `--` bug in a rewrite hook: N/A, the command arrives on stdin.
- musl SIGILL: N/A, release matrix is gnu/apple/msvc only.

### Measurements to add

- [ ] **Output-token A/B for rewrite on/off.** One report: compressed input →
  model wrote +50% output tokens, +18% total cost. `transcript_output.py`
  already measures output tokens for the output-saver; extend the same
  harness to rewrite on/off before widening savings claims.
- [ ] **Per-call work gate.** One report: a hook spawned work per tool call
  even with an empty index. trs rewrite ~4ms is fine; any future per-call
  work needs a cheap "is there anything to do" gate first.

### `trs ingest` signals from repo-packing tools

- [x] **Audit ignore-file fidelity**: audited 2026-11-21. trs uses the
  `ignore` crate (same engine as ripgrep) with `.gitignore`, `.ignore`,
  global gitignore and `.git/info/exclude` all enabled, so the ignore-file
  bug classes reported for those tools do not apply. Two real gaps found and fixed
  instead: `get_changed_files` now passes `-c core.quotepath=false` (non-ASCII
  paths came back C-quoted and never matched `rel_path`, silently dropping
  them from `ingest --changed`), and `config.exclude` is still a substring
  match (documented limitation, revisit only with a real case).
- [x] **Legacy encodings**: fixed. Non-UTF-8 files without NUL bytes are no
  longer silently skipped as "binary"; they surface in the digest's
  `unread` list ("incomplete: N paths could not be read"). UTF-16 and other
  NUL-bearing encodings still classify as binary; transcoding them needs an
  encoding dependency, deferred.
- Entity-level packing (#1642) and graph-aware selection (#1682) stay
  deferred: both need AST/symbol graphs, same reason as symbol-level dead
  code (Phase 2.7).

---

## Exegol (our agent desktop app, github.com/dPeluChe/exegol)

Found 2026-10-21 while auditing `trs stats --by-agent`: Exegol's `digest.ts` calls
`trs digest`, which does not exist (it ran the system `digest` and failed), and its
tests wrote 3,276 runs into the real `~/.trs` history in a month.

- [x] Exegol: call `trs ingest --print --budget 32k <path>` instead of `trs digest`; run its tests with a temp `TRS_HOME`. (Text sent to its dev.)
  **Done:** Done on the trs side: `trs ingest --print --budget 32k` prints the digest. The rest is Exegol work.
- [x] Exegol: show savings per agent from `trs stats --by-agent --json --days N` (#305; `--by-command --json` fixed too, each prints its own rows), and a `trs doctor` / `trs init --all --global` action.
  **Done:** Fixed the trs side in #305: `trs stats --by-agent --json` now carries a `by_agent` array. The doctor/init action is Exegol work.
- [x] Publish the Exegol line in `docs/index.html`, `README.md`, `README.es.md`, without the per-agent savings sentence: Exegol v0.6.0 has the `trs ingest` fix but no savings view yet. Add the sentence back when it does.
- [ ] Agents Exegol launches that trs has no input hook for: Aider, Goose, Amp, Crush. Kiro gets the output-saver block (no hook), so it is covered for replies only. The other 8 of its 14 CLIs have hooks. New integrations: rank against the backlog before starting.
- [x] `trs stats`: a failed command with empty output counts as 100% saved; leave failed runs out of the percentages.
  **Done:** Done in #209: `counts_toward_totals` leaves failed runs out (same as the Phase 2.9 P1 item). `--history` still shows the raw `saved_pct`.

## Cursor is now Grok Build (renamed 2026-11-30)

The Cursor editor is now the Grok Build desktop app, and the Cursor CLI is merging
into the Grok Build CLI (`grok` 2.x, running Cursor's agent harness). Sources: the
rename announcement and hands-on install write-ups (enjoy.dev, computingforgeeks.com),
read 2026-12-07. On the owner's Mac that day: `Cursor.app` (3.32.10) not yet
updated, `cursor-agent` still the legacy CLI (2026.10.22), and `agent` already a
link to `grok` 1.0.104 (since 2026-12-04).

- [ ] Desktop app on macOS after the update: check the bundle name in `/Applications` (detection uses `cursor` on PATH, `Cursor.app` and `~/.cursor`), that `~/.cursor/hooks.json` still fires `trs rewrite`, and that history attributes the run to the right agent. Write-ups say `~/.cursor`, the `cursor` launcher and the hooks file stay the same. `added: 2026-12-07`
- [ ] Switching the Cursor CLI to the Grok Build CLI: the docs describe `cursor-agent update --channel grok`, but cursor-agent 2026.10.22 has no `--channel` (checked 2026-12-07). The Grok Build CLI reads `~/.grok` (config, hooks, `AGENTS.md`) and `*.md` rules in `.grok/rules/`, `.cursor/rules/`, `.claude/rules/` (not `.mdc`), so a switched CLI loses the Cursor hook and keeps only the Grok output-saver block. Waiting until the switch reaches the owner's machine; then decide what `trs init cursor` says and installs for each side. `added: 2026-12-07`
- [ ] Re-test a Grok input hook on Grok Build CLI 2.x. It was left out on 1.0.70 because the rewrite bypassed deny rules and tripped its auto-mode classifier (`docs/development/agent-integrations.md`); 2.x runs a different harness. If it is safe now, Grok gets a hook and an `AGENTS` row in `src/rewrite_gate.rs`. `added: 2026-12-07`
- [x] Sandboxed runs were compressed but never logged: the desktop agent's sandbox (3.33.23) blocks writes outside the workspace and trs drops history errors silently. Seen 2026-12-07 on the owner's Mac (`trs doctor` failed in the sandbox, passed on the agent's unsandboxed retry).
  **Done:** `trs init cursor --global` adds the trs dir to `~/.cursor/sandbox.json` `additionalReadwritePaths`, uninstall removes it, `trs doctor` warns when it is missing and names the sandbox when run inside it. The Grok Build CLI uses `[sandbox]` in `~/.grok/config.toml` instead: not covered yet.
- [x] Names on every surface: the `cursor` integration is the "Grok Build app" (first mention "formerly Cursor") and `grok` is the "Grok Build CLI", across README/README.es, `docs/llms.txt`, the landing, `docs/support/agents.md`, the dev doc and the CLI display names. `trs init cursor` and `~/.cursor` keep the name (the app still uses them). `added: 2026-12-07`

## Rewrite safety follow-ups (incident 2026-11-29, #317)

- [ ] Replay real agent commands (Claude transcripts, `~/.trs` history) through `trs rewrite`: list what the lock rejects and wrapped programs that are not on PATH (functions, aliases). `added: 2026-11-30`
- [ ] Wrap programs named like a trs subcommand as `trs run X` (`diff`, `tail`) to get their compression back; the lock must accept that one form. `added: 2026-11-30`
- [ ] Split never_wrap into soundness (shell runs it differently) and policy (not worth wrapping); only soundness belongs in the lock. `added: 2026-11-30`
- [ ] Treat `env`, `nice`, `xargs` as exec wrappers so `nice cargo build` is wrapped again. `added: 2026-11-30`

## Phase 3: Agent integration follow-ups

Context: v0.5.6 fixed all 9 supported agents end-to-end.
See [`docs/development/agent-integrations.md`](../development/agent-integrations.md) for the per-agent reference.

- [x] **Split `router/handlers/common.rs`**: shipped in v0.5.10. Extracted ANSI/emoji/control-char utilities to `router/handlers/ansi.rs` (168 LOC). `common.rs` down to 466 LOC.
- [ ] **First-byte dispatch for SKIP_PREFIXES** (`src/rewrite.rs`). Current linear scan of ~20 `starts_with` checks. A first-char dispatch table would shave more than the `has_shell_op` byte-scan did on the non-operator path. Hot path, measurable.
- [ ] **Watch `router/handlers/parse/extra_download.rs`** (463 LOC). Mixes two concepts: HTTP protocol tracer (`curl -v` / `curl -I`) and body-content compressor. Not a hard violation yet, but a clean split would be `extra_download.rs` (protocol) + `http_body.rs` (body / JSON / base64). Revisit if file crosses 500 LOC.
- [x] **Proactive `.zshenv` check in install.sh**. If `~/.local/bin` is in the user's interactive PATH but NOT in `~/.zshenv`, IDE subshells will still fail. JSON hook commands now embed the absolute `trs` path at init time (Phase 2.10), which covers the hook path; this item remains for manual `trs` use and plugin agents.
  **Done:** Shipped (#50, #64): `zshenv_has_path` in `docs/install.sh`.
- [ ] **OpenCode TUI DrizzleError root cause**. Installing our plugin crashed OpenCode's TUI on startup once with a SQLite WAL init error. Couldn't reproduce. If users report it, the plugin file is the likely cause.
- [x] **`HookEvent::Unknown` variant**. Today unknown `hook_event_name` values default to Claude format. Silent misroute if a 4th client ships its own envelope.
  **Done:** Shipped (#77): an unknown event fails open.
- [x] **Wrap the whole command instead of editing its text: evaluated 2026-09-25, not worth it.** Measured on 49,286 real Bash results (45.8 MB, excluding the benchmark session). Multi-line scripts are 41% of bytes and pipelines 37%, but 89% of the script bytes change shell state (`cd`, `export`, heredocs), so wrapping would break cwd/env persistence. On what could be wrapped, the transforms safe for any output shape save 3.4% (scripts) and 1.7% (pipelines): about 0.5% of all bytes. Agents already filter their own pipes (`| tail`, `| grep`). Revisit only if a measured case shows `cmd | tail -N` cutting failures that a trs parser would have kept.
- [ ] **Research: plain-text hook protocols**. Some clients may pipe the command directly (no JSON envelope). `run_rewrite` handles this via fallback, but no real client uses it yet.

- [ ] **Resolve every suggested command against clap, not just the install hint**. 37 places across 13 files print a runnable `trs ...` for the user to type (`doctor_checks.rs` has 9, `upgrade.rs` 8, `init_show.rs` 4). #158 shipped a `trs report` that answered "Command not found", so a printed command is a promise that can be broken silently. v0.8.2 pins 2 of the 37, and only the subcommand path: the suggestions elsewhere carry flags (`--all --global --force`, `--budget`, `--coverage --json`) that the walk would not catch. `doctor::Check::hint` already funnels 9 of them through one field, which is the seam a shared resolver should use. Sized as its own cycle because fixing whatever it finds is the real work.
- [ ] **No end-to-end test for the install tails**. `trs init <tool>` shipped without the hint in v0.8.2 and only a manual run caught it; the paths are `--all`, single-tool, `--dry-run`, unknown-tool, and upgrade-child. Pinning them means a test that installs into a temp `$HOME`, and no test in the repo overrides `$HOME` today. windows-latest is a blocking job, so this needs to be written cross-platform on purpose rather than bolted on.

- [x] **Decide: truncate long `git log` bodies?** trs keeps every commit body whole: 17-22% cut with 100% of anchors kept. Similar tools cut 77-98% by keeping each body's first lines plus `[+N lines omitted]`, and they keep 12-47% of anchors. Measured on this repo, where commit bodies are unusually long. The tradeoff is a product call, not a bug.
  **Done:** Decided and shipped (#167): `condense_body` keeps the opening lines plus `[+N lines: git show <hash>]`.
- [x] **grep: group only when a file has 2+ matches, and strip match indentation.** Measured on 6 real searches: 5-10% fewer tokens with no match dropped. One case (`unwrap()`, 13.9K tokens) got worse, because trs already does something extra there. Look into why before changing it.
  **Done:** Shipped (#167). Re-measured 2026-11-28: dropping the `matches:` header (it repeats the `total:` line) saves about 1% and breaks 12 tests that pin it; not worth it. Grouping by directory is the Phase 2.11 "Repeated paths" item.
- [x] **Small `git diff` drops context lines.** Measured, not changed: keeping 1 context line per change costs 7.6 points of savings (23.7% to 16.1%) and raises anchors kept by 1.3 points (58.7% to 60.0%); the anchors lost are mostly the `index abc..def` hashes and the duplicated `diff --git a/ b/` paths that the file summary replaces on purpose. See docs/development/benchmarks/README.md.
- [x] **docker ps drops container IDs.** Measured, not changed: a 12-character ID costs 6-8 tokens per row (79 to 95 tokens for two containers, +20%), container names are unique and work in every docker command, and `--json` keeps the ID. Revisit if an agent is seen needing to match an ID from another output.

- [ ] **Evaluate: fold near-identical lines beyond timestamps (spacing, symbols, accents, numbers).** Measured 2026-09-25 on 49,532 real Bash results (46 MB), consecutive lines equal after each normalization: exact 177 KB (done), + whitespace +30 KB, + symbols +4 KB, + accents/case +1 KB, + digits +647 KB, timestamps only +30 KB (done: `(xN, until <time>)`). Not done because the matches were mostly code, where they destroy content: whitespace joins `  }` with `}` (indentation), digits join `152-  }` with `153-}` (line numbers). Revisit only if the fold can tell code from logs (e.g. only lines with a log level or timestamp prefix), and fold digits only inside known volatile fields (durations, PIDs, request ids) with first and last value kept.

- [x] **GitHub Copilot CLI: supported through the VS Code hook file, validated live 2026-09-25 (Copilot CLI 1.0.88).** It loads `~/.copilot/hooks/*.json`, sends the VS Code-compatible `PreToolUse` payload and honors `updatedInput`. Attributed as `copilot-cli` via `COPILOT_CLI=1`. Found through a user who saw no savings: the doctor reported the hook as configured while it had never fired, so `trs doctor` now names the configured agents and warns when no run has come through a hook.

### VSCode ecosystem (vanilla, not the forks)

- [x] **GitHub Copilot (VSCode), researched 2026-06, implementation turnkey,
  gated on live validation.** VS Code agent hooks (preview) speak Claude's
  format: `PreToolUse` + `hookSpecificOutput.updatedInput` +
  `permissionDecision`, exactly what `trs rewrite` already emits. Paths:
  user `~/.copilot/hooks/*.json`, workspace `.github/hooks/*.json`; VS Code
  ALSO reads `~/.claude/settings.json` + project `.claude/settings.json`, so
  users with `trs init claude --global` get de-facto coverage today
  (attributed as `claude`). Matchers are parsed but IGNORED (hook fires on
  every tool), safe: trs no-ops without `tool_input.command` (pinned by
  `test_hook_response_missing_command_returns_none`). Tool input is
  camelCase but the shell field is `command` (unaffected).
  TO SHIP `trs init vscode`: AiTool variant + VSCODE_HOOKS template with
  `TRS_AGENT=vscode trs rewrite` (own attribution), detection (`code` binary /
  `~/.vscode` / Copilot ext dir), uninstall paths, docs row.
  BLOCKER before shipping: validate interactively in VS Code (like Codex
  0.134) that `run_in_terminal` rewrites apply and `updatedInput` doesn't
  drop sibling fields (`isBackground`/`explanation`, merge vs replace is
  undocumented).
  SHIPPED: validated live 2026-06-09 (updatedInput applies cleanly to
  run_in_terminal); `trs init vscode` + TRS_AGENT=vscode attribution landed.
- [ ] **Continue.dev**: has a plugin API (`config.ts`, `slashCommands`, `contextProviders`). Worth a focused research pass like we did for Kilo/OpenCode/Droid.
- [ ] **Cody (Sourcegraph)**: VSCode extension with context-fetcher and custom commands. Check whether commands can prefix shell execution.
- [x] **Research pass**: decide whether VSCode-base agents warrant `trs init vscode-copilot` / `trs init continue` entries or a single `trs init vscode`.
  **Done:** Decided: one `trs init vscode`, with `vscode-copilot` as an alias (`src/ai_tool.rs`).

### Next agents: researched 2026-06-11, turnkey, gated on live validation

- [x] **OpenClaw, implemented, pending live validation** (`trs init
  openclaw`, plugin at `~/.openclaw/plugins/trs/` + config enable in
  `~/.openclaw/openclaw.json`). Plugin SDK (TypeScript):
  `before_tool_call` hook rewrites tool `params` (prepend `trs ` to the exec
  command, idempotency guard like OpenCode), and `resolve_exec_env` injects
  `TRS_AGENT=openclaw` into the exec environment, the cleanest cross-platform
  attribution surface in the catalog. Entry file via
  `definePluginEntry({ id, register(api) { api.on(...) } })`. TO RESOLVE at
  implementation: exact install path (workspace vs managed plugin dirs;
  install also supported via npm/local dir) and whether config registration
  in `plugins.entries.<id>` is needed. Validate live before shipping
  (install OpenClaw, confirm rewrite + attribution).
- [x] **Hermes (NousResearch/hermes-agent), implemented, pending live
  validation** (`trs init hermes`, plugin at
  `~/.hermes/plugins/trs-rewrite/` + `plugins.enabled` patch in
  `~/.hermes/config.yaml`, `HERMES_HOME` honored). Python
  plugin at `~/.hermes/plugins/<name>/` (`__init__.py` + `plugin.yaml`
  manifest listing `pre_tool_call`), registered via `register(ctx)` →
  `ctx.register_hook("pre_tool_call", fn)`; mutate `args` when
  `tool_name == "terminal"`, fail open otherwise. May require a `config.yaml`
  merge (a similar tool's Hermes integration does; reference cloned under
  _repos_2_learn).
  Validate live before shipping.
- [x] **Zed (Agent Panel)**: rules-only via AGENTS.md (native agent has no
  tool hooks, zed#52688); ACP external agents covered transitively. ACP
  interception tracked separately under Research.
- [x] **Devin CLI ("Devin for Terminal", Cognition), 16th agent, real
  programmatic hook** (`trs init devin-cli`, hook merged under the `hooks`
  key of `~/.config/devin/config.json` global / `.devin/config.json` project,
  matcher `exec`, command `trs rewrite --caller devin-cli`; preserves existing
  config; aliases `devin-terminal` / `dcli`). Distinct product from Devin
  Desktop (rules-only). **updatedInput live-validation pending:** docs confirm
  `decision`/`permissionDecision`+`additionalContext` but not
  `hookSpecificOutput.updatedInput`; shipped optimistically (2026-07 research),
  harmless no-op if ignored. Dedicated install needed because Devin's
  `.claude/settings.json` fallback uses matcher `Bash`, which never matches
  Devin's `exec` tool.

### Evaluated: no dedicated integration needed

- [x] **t3code (pingdotgg)**: evaluated; **not applicable for a `trs init` entry.** t3code is a web-GUI *wrapper* that orchestrates other agent CLIs (Codex, Claude, Cursor, OpenCode), not an agent itself. It doesn't run shell or expose its own hook surface. trs attaches transitively at the backend-agent layer (all four already supported), so `trs init <backend>` covers it. Attribution shows the backend agent, not "t3code". Open validation: confirm the hook fires through t3code's Codex *app-server* (JSON-RPC stdio) path, as we validated interactive Codex.

- [x] **Claude Code `agent_summary` background cost (gist, 2026-11-03)**: evaluated, **not for trs**. Claims (author's own, from OpenTelemetry, unverified) that Claude Code sends each background agent's transcript to a model every ~30 s for a 3-5 word status, about 16% of spend. Not shell output, so trs cannot reduce it, and the fix patches the client runtime (a Bun `--preload` that disables timers), which may conflict with the service terms and breaks silently on updates. Takeaway for the docs only: part of an agent's bill sits outside what trs touches, so keep the savings claims scoped to shell output. The video that pointed to it was not analysed.

### Ideas from a context-compression library

Context-compression layer (Python+Rust): compresses tool outputs / logs / files / RAG before the LLM, 60-95% fewer tokens. Broader scope than trs (we do terminal-command output via hooks; they do all content via library/proxy/MCP). Ideas worth a look, not adoption:

- [ ] **KV-cache effect of `TRS_AGENT=` prefix**: a similar tool stabilizes prefixes for provider KV-cache hits. Verify our attribution prefix doesn't bust prefix-caching; if it does, move attribution off the command prefix.
- [ ] **Reversible compression (CCR)**: store original locally, let the agent retrieve on demand. Interesting but conflicts with trs's one-shot simplicity; evaluate only if users ask for lossless recall.
- [-] **Proxy / MCP distribution**: similar tools ship a drop-in proxy and an MCP server. Duplicate of the "trs MCP server" item below; feeds the deferred trs-MCP value question.

### Dynamic prompt injection (deferred)

- [ ] **Kilo (`experimental.chat.system.transform`)**: plugin hook that mutates the assembled system prompt. `experimental.` prefix means API churn risk; useful for dynamic injection in a future feature.
- [ ] **Droid (`SessionStart` / `UserPromptSubmit`)**: per-session and per-turn context injection points.

### Output-saver coverage gaps

- [x] **Windsurf → Devin Desktop**: Windsurf rebranded to Devin Desktop (Cognition, 2026-06-02); Cascade replaced by Devin Local (EOL 2026-07-01). Devin Local exposes no shell hook/plugin API → stays rules-only. Done: variant renamed `Devin`, dual target `.devin/rules/trs.md` (frontmatter `trigger: always_on`) + legacy `.windsurfrules`, aliases devin/devin-desktop/windsurf/cascade.
- [x] **Cursor hook surface**: verified against current schema: trs already uses the only rewrite-capable hook (`preToolUse` + `updated_input`). `beforeShellExecution` is allow/deny only, so no migration. No change needed.

### Research before building

- [ ] **trs MCP server (desktop chat apps), value analysis FIRST**: Claude Desktop / ChatGPT-Codex / Gemini desktop don't run a shell; they only execute commands via an MCP server (e.g. Desktop Commander). The only attach surface is shipping a trs MCP with a `run` tool that returns compacted output. OPEN QUESTION (do not build until answered): is it actually valuable, given the user must register the MCP server + grant directory access in the desktop app? Weigh friction vs token savings before any implementation. Framework reference: ECC's capability-surface-selection guide: "Avoid MCP when the job is a one-shot local command" (trs is exactly that for CLI agents → CLI+hooks stays primary); MCP is justified ONLY to reach MCP-only clients (desktop GUI apps), so the whole question reduces to "is reaching desktop-GUI users worth the long-lived-server overhead?"
- [ ] **Context cost ideas, review 2026-12-18**: data and ranking in [context-cost-research.md](../development/context-cost-research.md). (A) repeated-output marker shipped in #346; a 30-day replay catches 1.2% of Bash output, while repeats behind a pipe, `;` or heredoc hold ~6x more (next: mark the repeat on the whole command's output, keeping Claude Code's persistent `cd`). Decide among: (B) read-only context audit in `trs doctor` (static prefix median 52k tokens per request, unused MCP servers, resumes after 1h = 71% of cache rebuilds); (C) compress MCP/Read output via PostToolUse `updatedToolOutput`, only after testing it works for built-in tools on the installed Claude Code; (D) cache-aware `trs stats`, weighting each saved token by the measured re-read multiplier (~51 reads, ~4.5x input price on Opus 5.5). Rerun `scripts/context-cost.py` first.
- [ ] **ACP (Agent Client Protocol) tracking**: JetBrains+Zed open standard (JSON-RPC stdio), now in Devin Local, Kiro, 25+ agents. Editor mediates terminal access. Potential future universal attach surface; investigate whether trs can sit in the ACP terminal path.

---

## Documentation drift (carry-over from v0.5.9)

- [ ] **Designate a source of truth for the agents matrix.** Today the same table lives in `README.md`, `README.es.md`, `docs/index.html`, and `docs/support/agents.md`. Proposed fix: HTML comments pointing at `docs/support/agents.md` as canonical; checklist in `CONTRIBUTING.md`; optional CI diff check.
- [ ] Same drift risk applies to: supported-commands table and built-in tools list. (The "8 of 9 agents" claim is gone.)
- [ ] Decide whether `docs/development/codebase-digest.md` should stay committed or move to a CI-generated release artifact.

### Writing convention: no em dashes

Rule added to the injected output-saver block in #143, then applied to the
tool itself. The convention now lives in `CONTRIBUTING.md` § Writing. What
shipped (#143, #144, #145) is in [`completed/2608.md`](./completed/2608.md).

- [ ] **Internal Rust comments** (425 left on 2026-11-28) and test assertion messages. Being
  cleaned as we touch the files rather than in one sweep, agreed 2026-08-26.
- [ ] **Regenerate `docs/development/codebase-digest.md`** after the next
  release. It is `trs ingest` output, so it picks the cleanup up on its own;
  the ~192 dashes left in it today come from source comments.

Not swept, on purpose: `docs/roadmap/completed/*.md` and `CHANGELOG.md` are
dated records of a past state, and rewriting a log falsifies it. Table cells
holding `—` for "no value" are a glyph, not prose.

### Doc audit, 2026-08-26

Checked every claim in the docs against the code rather than reading for
typos. What was corrected is in
[`completed/2608.md`](./completed/2608.md). Still open:

Resolved in the follow-up (#149):

Still open:

- [-] Parser for `kubectl` (not building it, see Phase 2.5). Deliberately not written blind: there is no
  cluster reachable here, so every shape would have been guessed. `kubectl
  get` is tabular and should fold like the others once real output exists.
- [x] **No file over the 500-line limit**: `command_registry_tests.rs` 508
  to 350, its verbatim-gate tests now `command_verbatim_tests.rs` (161).
  The source files are under it since #309 and #311: `commands.rs` 692 to
  469 (four variants wrap `#[derive(Args)]` structs in `commands_args.rs`,
  CLI unchanged), `command_registry.rs` 527 to 370 (the verbatim rules moved
  to `command_verbatim.rs`, re-exported).

### From the pre-release quality pass (2026-08-28)

Four reviewers went over `v0.7.5..HEAD`. All of it is done and recorded in
[`completed/2608.md`](./completed/2608.md), including the four items first
filed as deferred. Nothing left open from that pass.

### Found by the second quality pass, not fixed here (2026-08-28)

- [ ] **`--stats` reports the parser's byte count even when the exec path
  discarded it.** Root-caused: `classifier_exec.rs` has its own never-worse
  guard (`parsed.len() < stdout_ref.len()`), and when it falls back to raw,
  the parser has *already* printed its `CommandStats`. Those go to stderr via
  `eprintln!`, so they escape `parse_out::capture` and reach the user showing
  what the parser *would* have emitted. Measured: reports 139 bytes, emits 93.

  Scope is narrower than it looks, and worth stating exactly: the **tracker is
  correct** (`log_execution` receives `out_bytes`, which the fallback sets to
  the raw length), so `trs stats` and every savings number are accurate. Only
  the per-invocation `--stats` diagnostic is wrong, and only in the fallback
  case. Confirmed `--stats` does NOT change the compression decision.

  The fix is not a one-liner: the exec layer would have to suppress the
  parser's stats and print its own, but it does not know the parser's reducer
  name. Deferred on that basis, not on risk appetite.

- [ ] **`trs du` / `trs pgrep` fall back to raw on very small inputs.** Same
  exec guard, and here it is arguably right: for a 6-row `du` the compressed
  form is genuinely longer (+4 bytes a row) and the agent sees every row
  either way. Confirmed working from ~100 rows up (`du -ah src`, 251 rows,
  sorts correctly). Listed so nobody re-reports it as a parser bug.
- [x] **The `-c` detector matches any token starting with `-` and ending in
  `c`** (fixed in #307: one `is_shell_command_flag` helper, shared by the
  verbatim check and the Droid matcher), so `bash --norc -c 'sort x'` consumes `--norc` as the flag and misses
  the inner `sort`. Pre-existing, and it now applies on the hook path too.
- [ ] **`captures_output`'s `=` guard tests for a space, not any whitespace**,
  so a tab-separated line like `cargo\tbuild\t--release=x` now returns None
  where it used to be wrapped. Reachable only with tabs as argument
  separators, which agents do not emit.

### Installer and instruction-file hygiene (2026-08-28)

Both found while upgrading to v0.8.0 on a real machine.

- [ ] **`install.ps1` has no redirect fallback yet.** Same fix as the shell
  installer, not written: there is no PowerShell on this machine to test it,
  and the property that holds the final redirect URI differs between Windows
  PowerShell 5.1 and PowerShell 7. Guessing in the Windows install path is
  not worth the four lines it saves.

### What trs writes into agent configs (2026-08-28)

Audited the emitted artifact, not the templates, after noticing that a prompt
fragment is only as good as the context it lands in.

- [x] **A legacy block without sentinels still needs a human.** Its end cannot
  be located reliably and a bad cut eats the user's own instructions, so
  install names the heading to look for and stops there. It used to point at
  `trs audit-docs`, which scans a project root and cannot see
  `~/.codex/AGENTS.md` at all. A `trs doctor` check is the right home.
  **Done:** Done (#157): `trs doctor` reports a pre-sentinel block.
- [ ] **`install_rules` still has the non-refreshing early return.** Its two
  templates carry no sentinels, so there is nothing to refresh until they get
  some. Correcting my earlier note: I claimed those targets are "files trs
  creates whole", which is wrong, line 305 appends to an existing file
  preserving user prose. I could not get install to take that branch on a
  pre-existing `.windsurfrules` (file unchanged, no marker written), so the
  append path and the whole-file delete in `delete_rules_file` may or may not
  meet. Needs a reproduction before anyone acts on it.

Not a finding: four of the five inline targets (`opencode`, `kilo`, `droid`,
`devin`) are files trs creates whole, so there is no foreign content to
concatenate against. Only `~/.codex/AGENTS.md` mixes trs blocks with the
user's own rules, which is why it was the one that broke.

### Verbatim commands: known gap

- [ ] A compound shell script (`bash -c "cd x && awk '{print}' f.py"`) still
  reaches generic compression: `is_verbatim_invocation` reads the first token
  of the script only. Covering it means splitting the script on `&&`/`;`/`|`
  and treating the whole thing as verbatim if any segment is, which is a
  bigger change than the bug warranted. Field data says the direct forms are
  what actually run (`awk` 34, `iconv` 10, `cut`, `column`, `xxd`).

### Other drift found while sweeping (2026-08-26)

- [x] `docs/features/stats.md` § Summary shows a `trs savings:` block in a
  shape the binary no longer prints. The real header is `trs Token Savings`
  followed by `Period:` / `Total commands:` rows.
  **Done:** Fixed: the section shows `trs Token Savings` (#201).
- [ ] `memory/` is tracked in the repo (4 files, including `MEMORY.md`). It
  reads like agent working notes, it names a competing tool by name, and it
  duplicates state that lives outside the repo. Decide whether it belongs
  here at all.

---

## Phase 2.6: Internal architecture (May 2026 feedback)

Decoupling pass: "the project doesn't need more surface, it needs less internal
coupling and better quality measurement." Command knowledge was spread across
classifier / rewrite_decide / classifier_exec / stats_coverage.

- [x] **Unify command registry**: `src/command_registry.rs` is now the single
  source of truth for per-command facts (aliases, rewrite/known flags,
  keep_ratio, stderr policy). keep_ratio / combine_stderr / is_rewrite_command /
  is_known_binary all read from it. Behavior-preserving, golden-tested.
- [x] **Extract `ExecutionPipeline`** (#311). `execute_and_parse` only
  spawns and dispatches; the stages (stderr merge, generic, parse, pick,
  passthrough) are `Pipeline` methods in `exec_pipeline.rs`, and every exit
  ends in `Pipeline::done` (track + footer). `classifier_exec.rs` 431 to 73.
- [x] **Quality harness v1**: `tests/quality_harness.rs`: runs fixtures
  through their parsers (15 cases) and asserts signal preservation (error
  codes, failing-file basenames, failure marker) + reports per-case
  compression. Adding a case = one table row. First runs found and fixed 6
  real bugs: all-runners "no tests found" destroying unrecognized output;
  bun is_empty/success ignoring summary counts; bun FAIL-recap header
  dropped; vitest ❯ suites/tests unparsed + summary swallowed by the
  failure-details accumulator; cargo-test dropping panic location/message;
  build dropping rustc `--> file:line` locations.
- [ ] **Quality harness v2 candidates**: suggested-commands preserved;
  xcodebuild / gradle failure cases; raw recoverable.
- [ ] **Per-command config**: `[commands.cargo-test] max_failures = 20,
  preserve_backtraces = true`. Build on the existing `Limits`/`Hooks` config and
  the new registry. Granularity on top of the base config.
- [x] **`trs diff <cmd>`**: shipped in v0.6.12 (`src/diff.rs`). Raw vs compact
  header (bytes/tokens), the compact output, and the lines dropped/collapsed;
  `--json` too. Follow-up idea: feed the dropped-line analysis into a quality
  harness (shares benchmark's raw-vs-compact capture).
- [x] **Fix environmental doctor tests**: `check_config_dir` /
  `check_history_writable` depend on a writable real `$HOME` (via
  `tracker::home_dir()`); a test must not depend on the real home. Inject a temp
  HOME / path so the suite is hermetic.
  **Done:** Done (#180): `trs_dir` honors `TRS_HOME`; `.cargo/config.toml` sets it for tests.
- [ ] **File-size cleanup pass** `added: 2026-06-02`, keep reusable files under
  ~500 LOC. DONE in v0.6.12: `init.rs` 711 → 303 (AiTool registry moved to
  `src/ai_tool.rs`). Re-checked 2026-11-28: every file listed then is under 500
  now; `commands.rs` was split in #309, still over is `command_registry.rs` (527). Plus the
  `ExecutionPipeline` extraction below. Note: the v0.6.x doc-comments were
  reviewed and kept, they explain WHY (gotchas/decisions), not paraphrase.

---

## Phase 3.5: Codex integration (mostly shipped, re-checked 2026-08-29)

Field finding (May 2026), re-checked 2026-08-29 against a live install. Most
of this shipped without the section being updated, and one item sat here
describing a bug we then rediscovered the hard way three months later.

- [x] **Re-enable Codex PreToolUse hook.** Live: `trs doctor` reports
      `trs rewrite hook active (codex-cli 0.147.0)`.
- [x] ~~superseded~~ The repo
  asserts Codex doesn't support `updatedInput`
  (`src/init_templates.rs`, `src/init.rs`, `docs/features/init.md`), but current
  official Codex docs say `PreToolUse` *does* accept `updatedInput.command` with
  `permissionDecision: "allow"` (https://developers.openai.com/codex/hooks).
  Today Codex relies on rules/manual-prefix, not a real hook.
  **Done:** The hook shipped; the gate is in `src/codex.rs`.
- [x] **Keep AGENTS.md as fallback + output-saver only.** That is the current
      shape: the hook rewrites, AGENTS.md carries rules plus the output-saver
      block.
- [ ] **`doctor`: warn when modern Codex exists without a `trs rewrite` hook.**
  Currently doctor only flags *legacy* orphan entries; it doesn't notice a modern
  Codex that *could* use a hook but has none.
- [x] **`uninstall`: don't delete valid Codex hooks.** `scrub_legacy_codex_hook`
      keeps user entries in the same event, with a test pinning it.
- [x] **Output-saver dedup** (#155). Filed here in May and rediscovered in
  August by hitting it: the marker looked for `trs (Token-Reducing Shell)`
  while the codex prose writes it with backticks, so a second copy got
  appended, 2189 bytes on every session. Worth remembering that the backlog
  knew and the section title said "stale", so nobody read it.
- [x] **ChatGPT**: no direct `trs` install path for the ChatGPT desktop app (no
  shell-hook contract). Don't promise "ChatGPT" support except via Codex / Codex
  CLI. Audit any docs that imply otherwise.
  **Done:** Audited 2026-11-28: no ChatGPT install claim left in the README, docs or src.

---

## Phase 2.5b: Competitive landscape (May 2026)

Not every competitor competes at the same layer.

- Direct rivals to the core: **RTK** (PreToolUse hook, transparent rewrite,
  `gain`/`discover`/`session`, config, tee recovery, very close to trs core,
  https://www.rtk-ai.app/docs/) and **chop** (Claude/Gemini/Codex, 50+ filters,
  `.chop.yml`, SQLite tracking, and `chop diff <cmd>`, https://getchop.run/).
- `trs ingest` competes with **Repomix** (MCP, local/remote pack, grep/read,
  Tree-sitter compression, secret scanning, https://repomix.com/guide/mcp-server),
  not with shell-output compression.
- **Edgee / Tamp** compete one layer up as prompt/API proxies (tool-result
  reduction, tool-surface trimming), https://www.edgee.ai/token-compression,
  https://tamp.dev/whitepaper.pdf.

`trs ingest` is already well-differentiated (`--changed`, `--since-last`,
`--fresh`, `--deps`, `--symbols`, budget-aware packing, HEAD-keyed local cache).
Improvements to make:

- [ ] **`trs ingest --grep <pattern>`** over saved digests.
- [ ] **Secret scanning before including files** in a digest.
- [ ] **`--audit-loss` mode**: compare full vs signatures (full-vs-compact for
  ingest; mirrors the `trs diff` idea at repo scale).
- [x] **Docs**: make clear `trs ingest` is *incremental*, not just a repo packer.
  **Done:** README and `docs/features/ingest.md` say it.

---

## Phase 2.7: Ingest upgrade: codebase intelligence (2026-07)

Design study + rationale in `INGEST_RESEARCH.md` (temp doc, gitignored). Key
learning from studying **DeusData/codebase-memory-mcp** (arXiv:2603.27277):
symbol-level dead code needs AST/LSP (they hand-wrote ~15k LOC of per-language
type resolution); but the highest-value pieces run on the **import graph we
already build**, no new deps.

**Shipped this cycle** (PR #109/#111, draft):
- [x] `ingest` captures `pub(crate)`/`pub(super)` symbols (was dropping ~500).
- [x] `trs ingest --html`: self-contained visual report: KPIs, LOC-by-module
  bars (expandable to files), force-directed module dependency graph
  (click-to-pin), oversized files, assets/binaries. `--max-loc N`.
- [x] Validated across Rust / TS / Python / monorepo (module_of groups by
  directory so multi-root layouts don't collapse the graph).

**Next, copy from codebase-memory-mcp (all on the existing graph, zero AST):**
- [x] **Purpose layer.** Port `classify_layer`
  (`store.c:4485`): label each module `entry / api / core / leaf / internal`
  from fan-in/fan-out, with an auto reason ("high fan-in: 42 in, 3 out"). Add
  fan-in **hotspots** and optional **Louvain clustering** (natural subsystems).
  Plus an **"About" block** (README H1 + first para, manifest `description`,
  `//!`/docstring module purpose). Surface in BOTH the md digest and `--html`.
- [x] **Module-level dead code, done right (no more 105 false positives).**
  Apply their trust rules at directory/module granularity: **behavioral root**
  (no inbound imports + has outbound = entry point, keep) → only *no-in + no-out
  = candidate*; whitelist tests/`main`/`lib`/exports first; fail-safe
  (query error ⇒ non-dead). Label clearly as **module-level**.
- [ ] **Symbol/function-level dead code = defer to language tools.** Don't fake
  it without AST. Optionally shell out to `cargo`/`knip`/`vulture` and surface
  their result, or just print a one-liner pointing the user there.
- [x] **Duplicate-function detection.** MinHash+LSH over
  **token-shingles** (normalize identifiers/strings/numbers → placeholders),
  per function; needs only a function-boundary scanner, not a grammar. Threshold
  ~0.8 to catch diverged clones (the npm/pnpm/bun parsers). `SIMILAR_TO` list.
- [ ] **Confidence-weighted dep edges (later).** Adopt their registry model
  (`import_map 0.95 → same_module 0.90 → unique_name 0.75 → …`) to improve graph
  fidelity for multi-language repos.

---

## Phase 4: Analytics & Configuration

- [ ] `trs stats --graph`: ASCII bar chart (30-day view)
- [-] Version check notification (no auto-update)
  **Not doing:** Covered by `trs upgrade --check` and the hint in `--version`; no passive notice, by design.
- [ ] Consider migrating tracker from JSONL to SQLite (WAL mode, 90-day retention)
- [ ] Command mutation (inject `--porcelain` for more parseable output)
- [ ] Streaming mode for all parsers (not just tail)

---

## Phase 5: Plugin System (future evaluation)

- [-] TOML filter pipeline
  **Not doing:** Contradicts the Phase 2.9 "Do not copy" line on user TOML filters.
- [-] Eject system (copy built-in filter to local for customization)
  **Not doing:** Depends on the TOML filter pipeline, not being built.
- [-] Embedded stdlib of filters (compiled into the binary)
  **Not doing:** The built-in parsers already fill this role.
- [ ] SemanticDedup (shingle-based cross-block deduplication)

---

## Completed

### v0.5.16

- fix(template): tighter "Shell output" defensive paragraph in `standalone_file()`, directly counters the specific false belief that drove the v0.5.15 field-test failure ("compression podría ocultar detalle que necesito"). New wording: *"the compression is purely presentational: repetition and noise collapsed; signal preserved. There is no detail in raw output that the compressed form hides from you."* Still no mention of `TRS_SKIP=1` or `trs raw` by name; regression test still passes. See `docs/roadmap/completed/2605.md` § Defensive-line iteration for the option-A vs B vs C decision.

### v0.5.15

- fix(template): de-promote bypass to AI agents, `standalone_file()` no longer mentions `trs raw` or `TRS_SKIP=1` to Claude / Gemini / Cursor. Supersedes the v0.5.14 strengthening attempt; agents kept reaching for the escape hatch defensively, so visibility itself was the problem. README headline + `docs/llms.txt` "Configuration" link also demoted. Mechanism still works for humans via `trs --help`. Regression test guards against re-adding bypass mentions to the template.
- feat(stats): bypass telemetry, `tracker::log_bypass` records `TRS_SKIP=` observations from the JSON hook path. `stats --by-agent` adds a BYPASS column (count + rate); `stats --json` exposes top-level `bypass_count`. Lets the user measure whether the prompt-level intervention is reducing bypass per agent.
- refactor(tracker): extract `append_history_entry` private helper to dedupe I/O between `log_execution` and `log_bypass`.
- fix(templates): `CODEX_AGENTS_SECTION` imperative prefix, replaced soft "prefer prefixing" with explicit "you must prefix every shell command with `trs`" since Codex has no pre-execution hook; soft language was getting interpreted as optional and yielding 0% savings. Also refreshed Gemini hook format to the current matcher+nested-hooks shape.
- chore(repo): GitHub description updated from legacy `"Tars - TRS CLI"` to `"Token-Reducing Shell, terminal output compression for AI coding agents"`.
- See `docs/roadmap/completed/2605.md` for full session log + decisions.

### v0.5.14

- fix(grep): two-pass scan fixes path mangling on dashed filenames, `src/my-module/foo.rs:10:content` no longer parsed as `path="src/my"`. New algorithm: prefer `:N:` (match lines) in first pass, fall back to `-N-` (context lines) only if no colon-separated lineno found.
- fix(build): combine stderr for build tools, `cargo build/check`, `make/cmake`, `gcc/g++/clang`, `go build`, `swift build`, `xcodebuild` now merge stderr into parser input; errors and warnings were previously lost (only `cargo clippy` had this). `cargo test` is explicitly excluded.
- fix(template): sync `standalone_file()` with strong `trs raw` guidance, bold DO NOT, explicit "No prefix needed" line, routine commands listed. Next `trs upgrade` distributes the corrected version to all installed agent configs.
- fix(benchmark): `benchmark.sh` always `cd`s to project root regardless of invocation path; `timed_run` now distinguishes real timeout (exit 124) from command error (exit N), tests 6/9/10 no longer falsely show `(timeout)`.

### v0.5.13

- `gh pr diff` → GitDiff parser (~90% reduction)
- `gh pr checks`: new parser: pass/fail/pending summary, only non-passing checks with duration
- `gh run view`: new parser: title, conclusion, job counts, up to 3 annotations, URL
- `npm/pnpm/bun run format` / `format:check` → Lint parser
- `npm/pnpm/bun run lint:strict`, `lint:fix`, etc. → Lint parser (`starts_with("lint")`)
- `poetry run pytest` → Test parser; `poetry run ruff/mypy/pylint/black/flake8/isort` → Lint parser
- `git pull` / `git fetch`: new GitPull parser: strips remote progress noise, keeps branch updates and diff-stat (~85% reduction)
- `trs stats --by-command`: aggregates history by normalized command family, ranked by tokens saved
- `docs/llms.txt`: LLM agent discovery file following llms.txt spec
- `init_collision`: detects `rtk hook` format (rtk v0.37.2+ Windows binary hook)
- Refactor: split `extra_services.rs` (672 LOC) → `gh_pr.rs` + `gh_run.rs`

### v0.5.12

- Fix npm platform packages publishing at wrong version (0.5.9 since v0.5.10), artifact assembly now runs before version sync in release workflow

### v0.5.11

- `git grep` → Grep parser (was falling through to generic compression)
- `npm run` / `pnpm run` / `bun run`: route by script name: `build*` → Build, `test*` → Test, `lint`/`type-check` → Lint
- `npx @biomejs/biome`: package-name form now routes to Lint (short name `biome` already worked)
- Unified `trs.md`, replaces `trs-output-saver.md`; includes input-rewrite section + output-saver rules; migration removes legacy file on next install
- `trs init --global` writes `trs.md` alongside `hooks.json` for Claude Code and Gemini CLI
- Removed `@RTK.md` from `~/.claude/CLAUDE.md` (no longer needed, trs covers everything)

### v0.5.10

- Fast-path intercepts for `cat`, `head`, `sed -n X,Yp`, `filter_minimal` applied before subprocess spawn (10–35% savings)
- `git show`: `git stash show -p`, `stash pop`, `stash apply`, routed to GitDiff parser (~90% reduction)
- `gh pr view`: new GhPrView parser: title, state, author, url, labels, 3-line body preview (~45% reduction)
- `tsc` linter parser: `file(line,col): error TS6133: message` format, grouped by file (~80% reduction); dispatched via `npx tsc`, `pnpm dlx tsc`
- `git push/pull/fetch`: `remote:` progress lines stripped on success (~85% vs previous 34–41%)
- 10% ratio gate in `classifier_exec` (now dispatched to `exec_pipeline`), skips parser if `keep_ratio > 0.90`, falls through to generic compression
- Split `common.rs` (671 LOC) → `ansi.rs` (168 LOC) + `common.rs` (466 LOC); all callers unchanged via re-export
- Dropped unused crates: `grep-matcher`, `grep-regex`, `grep-searcher`
- `inject_file_path` free function refactored → `ParseCommands::with_file()` method; `classifier.rs` from 519 → 471 LOC

### v0.5.9

- `trs output-saver`: installs compact anti-preamble / result-first rules block into each agent's global config (8/9 agents)
- Stats header UX overhaul
- Brew install/upgrade handler
- Ping handler
- Swift / xcodebuild routing
- Collision check in `trs init`: detects competing hooks, `--replace` / `--force` / default-abort flow
- Credential preservation scan (`contains_credential`)
- Multilingual error keywords (10 locales)
- Fail-open on errors (`output_has_failure_signal`)
- Lint rule grouping: eslint/ruff/pylint/golangci-lint/cargo clippy grouped by file + rule

### v0.5.8 and earlier

- Pipe/redirect first-segment rewrite (v0.5.6)
- Chain-aware rewrite for `cd X && git Y` (v0.5.5)
- npm publish (`@dpeluche/trs`)
- First GitHub Release (v0.1.0)
