# Changelog

All notable changes to **trs** are documented here.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).


## [0.14.3] - 2027-01-02

### Bug Fixes

- **json:** The panics of cargo test keep one order; a script compares each build with the last release (#429)
- **ingest:** A digest carries the name of its repo; scripts for the release and for worktrees (#430)
- **doctor:** Each write check uses a file of its own, so two at once do not fail (#432)
- **exec:** The output on its way to a parser is in a private temporary file; one test program (#433)

### CI / Build

- A tag does not repeat the suite that main passed; the release build runs beside the tests (#431)

## [0.14.2] - 2027-01-01

### Bug Fixes

- Clean/trim print only the text; --json says null when there was no answer; ingest refuses bad values (#421)
- **release:** The Linux binaries start on any distro; doctor finds trs without which (#423)
- **cli:** Help and docs say what the binary does; one-line --version (#424)
- **windows:** Output-saver, discover, report and upgrade find the user's folder without HOME; faster doctor (#425)
- **json:** A plain file is not a broken link, and gh views keep one field order (#427)

### Refactor

- 500 lines at most per code file, checked by a test (#426)

### CI / Build

- Lint the scripts, pin every action by SHA, and make docker-smoke try every distro (#422)

## [0.14.1] - 2026-12-31

### Bug Fixes

- **ps:** Print chosen columns whole instead of summarizing them away (#397)
- **ls:** Keep the ISO date of a device in place; tests for init, the agent tables, Xcode and Gradle (#399)
- Uninstall removes every output-saver block; ingest --read never prints another project (#400)

### Documentation

- **roadmap:** Open tasks after 0.14.0 (#396)
- Check every page against the binary, and measure what agents read twice (#401)

### CI / Build

- **release:** Fail when an npm platform package is not published, and keep artifacts one day (#398)

## [0.14.0] - 2026-12-31

### Features

- **doctor:** Show the MCP servers and skills you never use (#386)
- **stats:** Group commands by what they are for (#392)
- **stats:** Show which files agents read, and run those commands as written (#393)
- **ls:** Print what most rows share once, and keep each folder's header (#395)

### Bug Fixes

- Small gaps left by the 0.13.0 sweep (#387)
- **uninstall:** Keep the user's own rules in .windsurfrules (#388)

### Documentation

- **research:** Correct the repeated-output figure and re-measure context cost (#385)
- Short roadmap, December archive and docs checked against the code (#389)

## [0.13.0] - 2026-12-30

### Bug Fixes

- **stats:** Use then_some for the efficiency window (#359)
- **tee:** Cut saved output on char boundaries and keep head and tail (#361)
- **tracker:** Redact secrets in bypassed commands before logging (#364)
- **classifier:** Never summarize a failed git transfer as ok or up to date (#362)
- **rewrite:** Block -n only when it is a real git commit option (#363)
- **rewrite:** Never edit a heredoc body when adding the agent label (#370)
- **output:** Keep permissions, dates, indentation and webpack warnings (#373)
- **classifier:** Give scripts, curl, go and sqlite3 their own format flags (#375)
- **rewrite:** Leave Claude Code searches and background commands unwrapped (#374)
- **parsers:** Keep the line that says why it failed (#378)
- **rewrite:** Find a skipped git hook anywhere in the command (#379)
- **init:** Install the Claude Code hook where Claude Code reads it (#380)
- **parsers:** Stop dropping build errors, advisories and trees (#382)
- **exec:** End when the command ends (#383)
- **rewrite:** Apply Claude's file and folder rules before approving (#381)

### Documentation

- Add ARCHITECTURE.md and CONVENTIONS.md (#365)
- Technical review report 2026-12-29 (#369)
- **roadmap:** Backlog entries from the 25 Dec audit (#358)

### CI / Build

- Pin the Rust version, action SHAs and job limits; add cargo audit (#372)

### Dependencies

- **deps:** Update Cargo.lock to clear RustSec advisories (#360)
- **deps:** Bump toml_edit (#376)
- **deps:** Bump htmd from 0.7.0 to 0.8.1 (#377)

## [0.12.2] - 2026-12-16

### Features

- **output-saver:** Drop "never invent" after its pre-registered test (#352)
- **output-saver:** Keep replies simple and check references before naming them (#354)

### Other

- **output-saver:** Verify-before-answering A/B; drop never-invent from the repo's Devin rules (#353)

## [0.12.1] - 2026-12-08

### Refactor

- **init:** Drop the pre-v0.7 migrations and the codex version gate (#349)

## [0.12.0] - 2026-12-08

### Features

- **upgrade:** Tell people at a terminal when a newer trs is out (#344)
- **rewrite:** One line for an output already shown in the same Claude Code context (#346)

### Bug Fixes

- **init:** Align the Codex hook and sandbox lines; name agents in doctor (#343)

### Documentation

- **research:** Context cost ratios; chain-rewrite tests the local build (#347)

## [0.11.0] - 2026-12-08

### Features

- **diff:** Print a moved block once (#313)
- **codex:** Let the workspace sandbox write the trs history (#335)

### Bug Fixes

- **go-test:** Keep each failure message with its own test (#323)
- **cursor:** Let the agent sandbox write the trs history (#333)
- **rewrite:** Keep the agent label on commands already prefixed with trs (#334)
- **codex:** Honor CODEX_HOME for every Codex path (#336)
- **init:** Follow each agent's config-dir env var (#337)

### Refactor

- **tests:** Move the verbatim-gate tests next to command_verbatim.rs (#319)
- **codex:** Drop the dead None branch of the hook version gate (#339)

### Documentation

- Mark the registry split and ExecutionPipeline done (#311) (#312)
- **benchmarks:** Rerun on 0.10.6; pin rtk to its clone build (#314)
- **brand:** Add a brand identity manual (#321)
- **copy:** Make every surface state the same facts (#324)
- **tasks:** Update the Exegol items and track the Cursor to Grok Build rename (#332)
- Rename Cursor to Grok Build app, grok to Grok Build CLI (#338)
- Announce v0.12.0 drops pre-v0.7 upgrade migrations; publish the Exegol line (#340)

### Website

- **site:** Drop em dashes from the prose and fix the agent count (#322)
- **site:** Add the main landmark, underline footer links, fix robots.txt (#325)
- **site:** Fix the UI friction found in the landing review (#326)
- **site:** One item leads in each card group; finish the polish findings (#327)
- **site:** Center the footer and close the gap above the last CTA (#330)

### Dependencies

- **deps:** Bump the cargo-minor group across 1 directory with 2 updates (#328)
- **deps:** Bump htmd from 0.5.6 to 0.7.0 (#329)

## [0.10.6] - 2026-11-30

### Bug Fixes

- **rewrite:** No rewrite can change what a command does (incident 2026-11-29) (#317)

## [0.10.5] - 2026-11-29

### Bug Fixes

- **stats:** --by-agent and --by-command --json print their own rows (#305)
- **rewrite:** Only a real -c marks a shell's command string (#307)
- **exec:** Timeout and bash -c take the stderr policy of what they run (#308)
- **rewrite:** A variable set at the head of a chain stays a shell variable (#315)

### Refactor

- **cli:** Move four subcommands' args out of commands.rs (#309)
- **exec:** Extract the execution pipeline; split verbatim rules out of the registry (#311)

### Documentation

- **roadmap:** Close items the code already shipped, drop the ones not doing (#306)
- Sync roadmap and stats JSON with #305-#309 (#310)

## [0.10.4] - 2026-11-29

### Features

- **gh:** Parse gh issue view and --comments (#296)

### Bug Fixes

- **hooks:** Pre-push tests no longer write into the repo from a worktree (#293)
- Fidelity items (git status/diff, ls -F, pytest reruns, ingest) and trs off PATH (#292)

### Performance

- **diff:** Drop the indent before compact diff change lines (#295)

### Documentation

- Competitor GitHub issue sweep and Phase 2.10 task list
- Images and token-oriented formats as references; Phase 2.11 roadmap (#294)
- Xcodebuild measured; benchmarks on main after v0.10.3 (#297)
- **seo:** List the 16 doc pages in the sitemap, drop the GitHub hreflang (#300)
- Credit trs authorship to Antonio Martínez (#302)
- **seo:** ITERIS as author, visible dpeluche.dev link, real favicon.ico (#301)
- Link ITERIS at its www canonical (#303)

### Dependencies

- **deps:** Bump the cargo-minor group across 1 directory with 6 updates (#299)

### Other

- Satisfy clippy needless_bool on rust 1.100

## [0.10.3] - 2026-11-07

### Bug Fixes

- **csv:** Write every table through one row helper (#267)
- **tables:** Print the replace summary outside the table, keep every db row (#268)
- **tables:** Keep every row, and the table when the command fails (#269)
- **replace:** Report what it could not do (#270)
- **search:** Report what it could not read (#271)
- **find:** Report what it could not read (#272)
- **find:** Reach the walker however the command is spelled (#273)
- **ingest:** Report what it could not read (#274)
- **ingest:** --read fails when it has nothing to print (#275)
- **diff:** Fail when the compact side cannot run (#276)
- **search:** Only .git and gitignored dirs are left out (#277)
- **stats:** --coverage no longer panics on non-ASCII commands (#281)
- **parse:** Never cut user text inside a multibyte char (#282)
- **json:** Every command prints one document under --json (#284)
- **replace:** Keep line endings; patterns that need a newline match across lines (#285)
- **init:** Files trs edits keep their CRLF line endings (#286)
- **csv:** Every command prints a table under --csv and --tsv (#287)

### Refactor

- Delete the unused reducer module (#279)
- Delete the unused formatter module and schemas (#280)
- Delete the dead leftovers the dead_code allows were hiding (#283)

### Documentation

- Record the thorough-and-bold test (#266)
- Document exit 2 on partial runs and what search and replace skip (#278)

### Testing

- Drop 12 tests that repeat another test line for line (#288)

## [0.10.2] - 2026-11-06

### Bug Fixes

- **json:** Report every trs failure as one document on stdout (#256)
- **json:** Keep the child's stderr inside the document (#257)
- **err:** Print a table under --csv and --tsv (#258)
- **exec:** Start every user program through build_command (#262)
- **json:** Report usage errors and ingest failures as a document (#263)
- **tsv:** Keep every row on one line with its columns (#264)

### Testing

- **json:** Run the output contract on Windows too (#259)
- **search:** Run the search tests against a fixed tree (#260)
- Finish the search fixture and tighten the output contract (#261)

## [0.10.1] - 2026-11-06

### Bug Fixes

- **json:** Report a failure in one document (#251)
- **grep:** Count every match in the JSON counts (#252)
- **output-saver:** Say when the exit line has no path (#253)
- **err:** Print one JSON document under --json (#254)

### Dependencies

- **deps:** Bump ignore from 0.4.33 to 0.4.34 in the cargo-minor group (#229)

## [0.10.0] - 2026-11-06

### Bug Fixes

- **init:** Count what each agent's row reports (#233)
- **run:** Always propagate the exit code (#235)
- **run:** Read child output while it runs (#236)
- **bun:** Count suites from what bun prints (#238)
- **npm:** Stop reporting success when node --test failed (#239)
- **json:** Let the exit status decide the verdict (#240)
- **search:** Fail on a path that does not exist (#242)
- **grep:** Stop counting context lines as matches (#243)
- **search:** Make --limit cap results, not files (#244)
- **exit:** Report a killed child as 128+N (#245)
- **diff,benchmark:** Exit as the measured command did (#246)
- **parse:** Do not call empty test output a pass (#247)
- **json:** Print one document on every path (#248)
- **exit:** Keep failure notices where they can be read (#249)

### Documentation

- Drop cargo install, trs is not on crates.io (#234)

### Testing

- Remove tests that cannot catch a regression (#237)
- Assert what commands print instead of that they ran (#241)

## [0.9.2] - 2026-11-05

### Features

- **diff:** Share a byte budget across a large diff (#231)

### Bug Fixes

- **pages:** Keep the codebase digest out of the site build (#228)

### Other

- Score facts and measure what agents go back for (#230)

## [0.9.1] - 2026-11-05

### Features

- **classify:** Route runners to the parser of what they run (#226)

### Bug Fixes

- **git:** Never call a diff empty when it has output (#221)
- **parse:** Never answer "clean" or "empty" for output a parser could not read (#222)
- **git:** Run git in English so its parsers can read it (#223)
- **diff:** Keep what a compact diff was losing (#224)
- **build:** Stop reducing output to "build: ok" (#225)

## [0.9.0] - 2026-11-05

### Features

- Rest of P2 (AgentPolicy table, legacy hook identity, one-spawn plugins, doctor plugin checks, stats recall) (#210)
- P3 measure before claiming (block size, A/B with control, rerun rate, unique-id needles, stamps) (#211)
- **output-saver:** Shrink the block after pre-registered A/B tests (#212)
- **rewrite:** Opt-in real exit status for piped build and test checks (#213)
- **output-saver:** Targets for Grok Build, Kiro and OpenClaw (#214)
- **init:** Hooks for Trae and Mistral Vibe (#216)

### Bug Fixes

- P1 from the learn-repos sweep (plugin pipes, permissions, help, worktrees, comments) (#208)
- P2 small and cheap (passthrough tail, anchor guard, stats totals, atomic writes, ratchet, Droid/Cursor rules) (#209)
- **rewrite:** Keep every tool input field when rewriting a command (#215)
- **rewrite:** Never rewrite for Grok running Claude's hook (#218)

### Documentation

- **roadmap:** Add the learn-repos sweep, prioritised P1 to P4 (#207)
- **grok:** Record the verified target and why it gets no hook (#217)
- **roadmap:** Close P4 items that measured too small (#219)

### Dependencies

- **deps:** Bump the cargo-minor group across 1 directory with 4 updates (#205)

## [0.8.10] - 2026-10-22

### Documentation

- Make usetrs.dev match v0.8.9 and the binary (#201)

## [0.8.9] - 2026-10-19

### Bug Fixes

- **opencode:** Load the plugin on OpenCode 2.x as well as 1.x (#199)

### CI / Build

- Remove the dormant Tenki quick job (#197)

## [0.8.8] - 2026-10-08

### Testing

- Share the git and fake-program helpers between integration tests (#194)

### CI / Build

- **release:** Clean this crate's build output after a release (#193)
- **release:** Make the cleanup the last command of the release, with --wait (#195)

## [0.8.7] - 2026-10-08

### Bug Fixes

- **exec:** Honor an explicit format on short output, and route by the real command (#184)
- **gh:** List parsers keep the columns an agent acts on (#186)
- **main:** Exit quietly when the reader of the output closes the pipe (#185)
- **output-saver:** Ship the Cursor rule as a local plugin with alwaysApply (#188)
- **git-status:** "No commits yet" is not a staged file (#191)

### Documentation

- Record why diff context lines and docker ps IDs stay as they are (#189)
- Replace the "68-99%" claim and the stale size and speed numbers (#187)
- Remove a benchmark script that cannot reproduce anything (#190)

### Dependencies

- **deps:** Bump rustls from 0.23.40 to 0.23.45 (#183)

## [0.8.6] - 2026-10-07

### Bug Fixes

- **test:** Keep test runs out of the developer's ~/.trs (#180)
- **exec:** Pass the command's own --json/--raw/--stats through, and never cut JSON (#181)

## [0.8.5] - 2026-09-26

### Features

- **parse:** Maven and Gradle parsers (#178)

## [0.8.4] - 2026-09-26

### Features

- **output-saver:** Install for VS Code Copilot and Copilot CLI (#175)

### Bug Fixes

- **init:** Install global hooks even with a project hook in ~, and keep Gemini's hook (#176)

## [0.8.3] - 2026-09-25

### Features

- **compress:** Fold repeats as (xN) and cut dense lines, safely for any output (#171)
- **compress:** Fold log lines that differ only in their timestamps (#172)
- **init:** Copilot CLI support, and doctor warns when a hook never fired (#173)

## [0.8.2] - 2026-09-25

### Features

- **doctor:** Report the state of the rules blocks (#157)
- **report:** One command to send a coverage report, and one for a bug (#158)
- **report:** Point at the two report commands from install and upgrade (#159)
- **parse:** Condensed git log, grep that keeps context, and no silent drops (#167)

### Bug Fixes

- **rewrite:** Never compress output that another program reads (#162)
- **benchmark:** Report what trs printed, and add a check for what it kept (#163)
- **parse:** What trs lost or invented, found by benchmarking against real output (#166)

### Documentation

- **benchmarks:** Trs against six similar tools, scored for what survives (#165)

### CI / Build

- Make the Tenki tier opt-in, the GitHub gate runs alone by default (#164)

### Website

- **site:** Publish measured numbers instead of best cases (#168)

### Dependencies

- **deps:** Bump the cargo-minor group across 1 directory with 3 updates (#161)

## [0.8.1] - 2026-08-29

### Bug Fixes

- **install:** Resolve the release from two sources, not one (#154)
- **init:** Refresh rules blocks on drift, centralize the sentinels, tidy the upgrade output (#155)

## [0.8.0] - 2026-08-28

### Features

- **output-saver:** No em dashes, no slop, and stop shipping the tell (#143)
- **parsers:** Compress du, lsof and pgrep (#147)
- **parsers:** Gh api boilerplate, plus a full documentation audit (#148)

### Bug Fixes

- **compress:** Never compress commands whose output is their layout (#146)
- **registry:** Stop the coverage report lying in both directions (#149)

### Refactor

- Split ten oversized files, and parse ollama (#150)

## [0.7.5] - 2026-08-13

### Features

- **aws:** Compress recursive s3 output from receipts to counts (#131)
- **find, stats:** Tier find output by size, add `stats --gaps` (#132)
- **stats:** Show recent efficiency next to the lifetime mean (#139)
- **stats:** Add --days, and window the gaps view by default (#140)

### Refactor

- **stats:** Fold --gaps into --coverage, document the windows (#141)

### CI / Build

- Split CI into a Tenki quick tier and a GitHub full gate (#130)
- Move the quick tier back to GitHub runners, cancel superseded runs (#135)
- Adopt tenki-standard-small-2c-4g as the quick-tier default (#138)

### Dependencies

- **deps:** Bump the cargo-minor group across 1 directory with 4 updates (#134)

## [0.7.4] - 2026-07-29

### Bug Fixes

- **rewrite:** Stop doing text surgery on commands we can't parse (#127)

### Dependencies

- **deps:** Bump the cargo-minor group across 1 directory with 7 updates (#123)

## [0.7.3] - 2026-07-28

### Bug Fixes

- **output:** Never claim success for a failed command; stop capturing compressed output (#124)

## [0.7.2] - 2026-07-28

### Features

- **ingest:** In-band budget warning for --agent large digests (#119)
- **output-saver:** Split "Code authoring" into its own section (#121)

## [0.7.1] - 2026-07-18

### Features

- **ingest:** --agent implies --print (digest to stdout) (#117)

## [0.7.0] - 2026-07-18

### Features

- **core:** Never-worse output guard + lock exit-code fidelity (rtk 0.43.0) (#105)
- **output-saver:** Sharpen rules with caveman/ponytail learnings (lean) (#104)
- **output-saver:** Add --verify to confirm agents picked up the block (#106)
- **ingest:** --html visual codebase report with dependency graph (#111)

### Bug Fixes

- **ingest:** Capture pub(crate)/pub(super) symbols in Rust digests (#109)

### Refactor

- **output:** Make trs init/upgrade/doctor output scannable (#103)
- Extract inline test modules to *_tests.rs (under 500 LOC) (#110)
- Apply ingest learnings — dedup + LOC splits (#112)

### Documentation

- Genericize competitor references in guard/exit-code comments (#107)

### CI / Build

- **release:** Pin npm to 11.x for publish (npm@latest 12.x needs node ≥22) (#116)

### Dependencies

- **deps:** Bump the cargo-minor group across 1 directory with 2 updates (#99)
- **deps:** Bump actions/cache from 5 to 6 (#97)
- **deps:** Bump actions/checkout from 6 to 7 (#98)
- **deps:** Bump actions/setup-node from 6 to 7 (#113)
- **deps:** Bump the cargo-minor group with 4 updates (#114)

## [0.6.17] - 2026-07-07

### Features

- **classifier:** Route by basename, bare py linters/formatters, timeout unwrap (#101)
- **devin-cli:** Devin CLI programmatic hook — 16th agent (#100)

### Documentation

- **diff:** Feature page for trs diff + llms.txt entry (#92)
- **roadmap:** OpenClaw + Hermes agent research — turnkey, gated on live validation (#93)

### Dependencies

- **deps:** Batch dependabot updates — actions + cargo (#94)

## [0.6.16] - 2026-06-09

### Features

- **rewrite:** Fail open on unrecognized hook_event_name (#77)
- **coverage:** Close field-data compression gaps (git commit/ls-files, cargo fmt, bash -c) (#78)
- **quality:** Signal-preservation harness + 3 parser bugs it caught (#79)
- **logs:** JSON structured-log field extraction (reducer + builtin tail) (#76)
- **devin:** Rename Windsurf agent to Devin Desktop + dual rules target (#75)
- **vscode:** VS Code Copilot agent support — 12th agent (#81)

### Documentation

- **roadmap:** VS Code Copilot research — turnkey spec, gated on live validation (#80)

## [0.6.15] - 2026-06-05

### Features

- **release:** Automate CHANGELOG + release notes with git-cliff (#72)

### Testing

- **ci:** Mark live-network html2md tests as #[ignore] (#73)

## [0.6.14] - 2026-06-04

### Refactor

- Split oversized modules under 500 LOC (7 modules incl audit_docs) + v0.6.14 (#71)

## [0.6.13] - 2026-06-04

### Features

- **pi:** Support Pi coding agent (pi.dev) via bash spawnHook extension (#69)

### Documentation

- **roadmap:** Mark trs diff shipped (v0.6.12); init.rs split done, remaining splits tracked

## [0.6.12] - 2026-06-02

### Features

- **diff:** Trs diff <cmd> — raw vs compact + exactly what was dropped (#66)

### Refactor

- Extract AiTool registry to src/ai_tool.rs (init.rs 711 -> 303) (#67)

## [0.6.11] - 2026-06-02

### Bug Fixes

- **doctor,install,upgrade:** PATH-dup detection, zshenv env-source, clean re-upgrade msg (#64)

## [0.6.10] - 2026-06-02

### Features

- **output-saver:** Cap agent code comments to brief reference notes (#62)

### Bug Fixes

- **#60:** Forward-slash path output on Windows (search/find) (#61)

## [0.6.9] - 2026-06-02

### Bug Fixes

- **#58:** Run trs on a 16 MB worker thread (Windows parse-test stack overflow) (#59)

## [0.6.8] - 2026-06-02

### Bug Fixes

- **#53:** Windows-safe OpenCode/Kilo plugins + shell-routed execution (#57)

## [0.6.7] - 2026-06-02

### Features

- **codex:** Enable PreToolUse rewrite hook (codex>=0.134) + AiTool identity registry (#55)

### Refactor

- Unify per-command knowledge into a single command registry (#54)

## [0.6.6] - 2026-05-23

### Features

- Agy feedback roundup — history ordering, install UX, find polish, monthly rotation (#50)

### Bug Fixes

- **antigravity:** Revert v0.6.5 jetski hook integration, move to rules-only (#51)

## [0.6.5] - 2026-05-22

### Bug Fixes

- **hooks:** Correct Antigravity (jetski) integration + Codex orphan sweep (#47)

### Documentation

- Update Antigravity (IDE + agy CLI) integration details (#48)

## [0.6.4] - 2026-05-20

### Features

- **init:** Antigravity 2.0 — IDE + CLI via shared Gemini hooks (#45)
- **release:** Migrate to npm Trusted Publishing (#46)

## [0.6.3] - 2026-05-19

### Features

- **output-saver:** Doctor validation + stronger research-backed prompt (#44)

## [0.6.1] - 2026-05-14

### Features

- **stats:** --coverage parser-gap analysis (#41)

## [0.6.0] - 2026-05-14

### Features

- Transparent_prefixes, init --dry-run, codex fixes (#38)

### Refactor

- Split init/rewrite, add  interactive command (#39)

## [0.5.16] - 2026-05-01

### Bug Fixes

- **template:** Tighter "Shell output" defensive line (#37)

## [0.5.15] - 2026-05-01

### Features

- **prompt+stats:** De-promote bypass to agents, add bypass telemetry (#36)

## [0.5.14] - 2026-04-30

### Bug Fixes

- **grep+build:** Two-pass grep scan, stderr combining for build tools (#35)
- **templates:** CODEX_AGENTS_SECTION imperative prefix; refresh Gemini hook format

### Documentation

- **output-saver:** Discourage trs raw for routine commands

## [0.5.13] - 2026-04-28

### Features

- Gh run view parser + npm/pnpm/bun run format routing (#32)
- Poetry run routing, lint:* variants, git pull parser, rtk v0.37.2 hook (#33)

### Documentation

- Add llms.txt for LLM agent discovery
- **llms.txt:** Shorten blockquote to spec-compliant 1-3 sentences
- **llms.txt:** Remove duplicate links, clean up structure

## [0.5.12] - 2026-04-24

### Bug Fixes

- **release:** Sync platform package versions after artifact assembly (#29)

### Documentation

- Update for v0.5.11 — trs.md, git grep, npm/pnpm run, @biomejs/biome (#27)

## [0.5.11] - 2026-04-24

### Features

- **output-saver:** Unified trs.md — input-rewrite + output-saver, trs init writes it (#25)

### Dependencies

- **deps:** Drop unused grep-matcher / grep-regex / grep-searcher (#22)

## [0.5.10] - 2026-04-23

### Features

- V0.5.10 — tsc parser, git push compression, ratio gate, common.rs split (#23)

### Bug Fixes

- **fmt:** Apply cargo fmt to extra_services, classifier, commands_parse, read_intercept (#24)

### Documentation

- **install:** Move installer to docs/ so Pages serves it
- Reorganize docs/ into support / features / development / roadmap
- Populate support/, features/, development/ with new references
- Restructure README + landing around agents / commands / features
- **readme:** Drop redundant Tech stack + Features, reorder install
- **readme:** Flip quick-start order, move config out, reference table
- **readme:** Drop Safety&quirks, reorder standalone, uniform link style
- **readme:** Uniform link styling in For contributors table
- **readme.es:** Clean up Spanglish, keep tech terms in English
- **readme:** Attribute Why to Iteris team + fix benchmarks link label
- **landing:** SEO polish + Features cleanup + Output saver section
- **roadmap:** Track documentation drift as deferred work
- **commands:** Stub redirects for v0.5.9-shipped doc URLs

## [0.5.9] - 2026-04-21

### Features

- **domain:** Migrate to usetrs.dev custom domain
- **stats:** Add -n/--limit; default top 15, history 20

### Bug Fixes

- **naming:** Catch remaining TarsCLI mentions + npm bug

### Documentation

- **readme:** Restructure install / quick start / dev sections
- **naming:** Anchor trs as Token-Reducing Shell, retire TARS CLI label
- **naming:** Sweep remaining TARS CLI refs in module doc-comments
- **readme:** Bold the T-R-S initials so the acronym is visible

### Other

- Tars-cli → trs-cli (Cargo package + all rustdoc paths)

## [0.5.8] - 2026-04-21

### Features

- **upgrade:** Chain hook + output-saver refresh after binary upgrade
- TRS_SKIP bypass + version upgrade hint + upgrade pre-refresh guards
- Python traceback + ps aux parsers, npx routing, stats display fixes
- Curl body compression + gh api routing
- Agent attribution — TRS_AGENT tag + stats --by-agent breakdown

### Documentation

- **roadmap:** Flag extra_download.rs for future split
- **v0.5.8:** Test count refresh, agent attribution docs, session log

### Other

- Trs upgrade + post-install UX polish

## [0.5.7] - 2026-04-20

### Features

- **stats:** Explicit date range + today breakdown + last command + history hint
- Ping handler + swift build classifier route
- Xcodebuild routing + BUILD FAILED sentinel
- Brew install/upgrade handler
- **safety:** Multilingual error detection + fail-open + credential preservation
- Trs audit-docs — static analysis of agent instruction files
- **audit-docs:** Detect embedded code/queries/tables that belong elsewhere
- **audit-docs:** Resolve code-fence symbols against project source
- Surface audit-docs from doctor + rules-file suggestions
- **doctor:** Always surface audit-docs hint, not just on bloat
- **init:** Add output hygiene block to rules templates
- **init:** Pre-install collision check for competing compressors
- **init:** Follow @imports in Claude/Gemini rule files
- **init:** Explicitly recommend --replace in collision report
- Trs output-saver — install output-reduction rules into agent configs
- **output-saver:** Add OpenCode support via ~/.config/opencode/AGENTS.md
- **output-saver:** Add Kilo and Droid support via AGENTS.md globals

### Bug Fixes

- **audit-docs:** Reduce noise from heading-only dups + npm-package false positives
- **init:** Scrub competitor hooks from their actual file on --replace

### Refactor

- **init:** Scan both home and project paths regardless of --global

### Documentation

- Capture user feedback for trs stats header enhancements
- **roadmap:** Phase 2.5 — ideas from token-optimizer competitor analysis
- Update roadmap + session log + AGENTS.md for v0.5.7
- **v0.5.7:** Roadmap, session log, agent integrations matrix
- **roadmap:** Add VSCode ecosystem + deferred agent work to Phase 3
- **narrative:** Rewrite origin story — price pressure, rtk inspiration, broader scope
- **narrative:** Trs as own initiative, single mention of rtk in the paragraph
- **narrative:** Credit rtk's growth trajectory, not just "another team"
- **narrative:** Rtk as validation, not trigger — disambiguate publish motive
- **narrative:** Fork-in-the-road framing — continue vs migrate
- **pre-release:** Resolve contradictions + retract false claims
- **attribution:** Clarify Iteris product / dPeluChe publisher relationship

### Other

- Cargo fmt

## [0.5.6] - 2026-04-18

### Bug Fixes

- **install:** Default to XDG ~/.local/bin — zero-friction install (#13)
- **v0.5.6:** Ingest levels differentiation + git branch compression (#14)

### Other

- 9-agent integration audit + honest-compression polish (#15)

## [0.5.5] - 2026-04-17

### Features

- **ingest:** URL + owner/repo shorthands + spark integration (#12)

## [0.5.4] - 2026-04-16

### Features

- **init:** Add Factory Droid + polish error UX
- **init:** Smart JSON merge preserves existing settings.json config
- **init:** Antigravity/Windsurf rules, install detection, status+usage default
- **ingest:** Clean --output contract — no shadow save when path is given
- **ingest:** Stdout = path by default, --print for content (Unix-style)

### Bug Fixes

- **page:** Real SVG flow diagram + preserve digest code-block newlines

### Documentation

- **page:** Reframe landing — laboratory-style benchmarks, updated install
- **page:** Major landing rework — flow, origin, collapsible demos, digest block, install tabs
- **page:** Add SVG flow diagram to the digest section
- **page:** Duplicate install tabs near hero + CTA banner before compression
- **page:** Remove redundant curl box from hero (install tabs are next)
- **page:** Tighten hero — UX review pass
- **seo:** Open Graph + Twitter Card + JSON-LD + og-image.png

## [0.5.3] - 2026-04-16

### Bug Fixes

- **npm:** Shell wrapper searches multiple candidate paths for platform binary

## [0.5.2] - 2026-04-16

### Features

- **ingest:** Stale detection, --since-last, --fresh check, HEAD sha in --list
- **stats:** Show date range and tokens-per-day in summary
- **rewrite:** Generalize chain handling + stats period format
- **install:** Add universal install script (curl|sh) for macOS/Linux + PowerShell for Windows

### Bug Fixes

- Clippy lints from Rust 1.95 (CI uses newer toolchain)

### Performance

- **npm:** Replace Node wrapper with shell script — 2.8x faster startup

### Documentation

- **benchmarks:** Move to docs/benchmarks + add chain-rewrite bench + README

## [0.5.1] - 2026-04-16

### Features

- **init:** Add --all flag to install hooks for all supported tools

### Bug Fixes

- **rewrite:** Use hookSpecificOutput format for Claude Code PreToolUse hooks
- **init:** Add restart notice after hook install + detect settings.json hooks

### Documentation

- Add trs init --all to README examples

## [0.5.0] - 2026-04-16

### Features

- **ingest:** Add dependency graph — header summary + --deps flag
- **go-test:** Add go test parser with verbose and default mode support
- **npm:** Migrate to optionalDependencies pattern (biome-style)

### Bug Fixes

- **deps:** Resolve @/ alias imports (Next.js/Vite) in dep graph
- **deps:** Add Go module-path import resolution
- **deps:** Resolve absolute Python package imports (from pkg.sub import)
- **ingest:** Skip 'archives' dir + Python absolute import resolution
- Remove unused re-export of extract_raw_imports from deps.rs
- UTF-8 truncation safety, pytest -q mode, Google Antigravity support
- Remove unreachable tsc pattern and unused variable in go_test parser
- **npm:** Use @dpeluche scope for all packages
- Remove file with invalid path (space prefix) that breaks Windows checkout

### Refactor

- **ingest:** Split deps.rs and collect.rs into smaller modules

### Documentation

- Add --deps flag to README, help text, and AGENTS.md ingest module listing
- Add go test, antigravity to README and AGENTS.md
- Mark go test and antigravity as completed in roadmap
- Add April 2026 completed tasks log
- Clean TASK_TODO — remove completed items, keep only pending

### Other

- Split monolithic router.rs into modular handler architecture
- Split all files to max 500 lines for opensource quality
- Apply cargo fmt

<!-- generated by git-cliff -->
