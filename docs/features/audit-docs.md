# `trs audit-docs`: find bloat in CLAUDE.md / AGENTS.md / rules files

Agent instruction files (`CLAUDE.md`, `AGENTS.md`, `.cursor/rules/*.mdc`,
`.windsurfrules`) get loaded into **every** agent session, every turn,
every project open, every conversation start. Bloat in these files is
the single most expensive kind of bloat because it multiplies across
every interaction.

`trs audit-docs` is a static analyzer that finds:

- Cross-file duplicate sections (SimHash over 3-word shingles; flags
  blocks with Hamming distance ≤ 6, i.e. ≥ 90% similar).
- Dead `@imports`, references to files that don't exist.
- Long code, SQL, JSON or YAML fences and tables that belong in their own
  files rather than inline in rules.
- Code fences whose declared symbols already exist in the project's
  source tree (so you can replace the snippet with a `src/…:NN` link)
  or don't exist yet (so you can extract them into new files).

## Quick reference

```bash
trs audit-docs                  # audit current directory
trs audit-docs path/to/docs     # audit a specific folder
```

The output groups findings by file with line numbers and a short
one-line description. Nothing is modified. This is a read-only
report.

## What it scans

By default, these paths in the current directory (if they exist):

- `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, `CURSOR.md`, `.windsurfrules`
- `.md` and `.mdc` files under `.cursor/rules/`, `.devin/rules/`,
  `.windsurf/rules/`, `.agent/rules/`, `.agents/rules/` and `.codex/rules/`
- `docs/development/agent-integrations.md`

They are read even when `.gitignore` lists them.

## Duplicate detection (SimHash)

Text blocks are split on double-newlines, tokenized into 3-word
shingles, FNV-1a hashed into 64-bit SimHashes. Two blocks with Hamming
distance ≤ 6 are considered near-duplicates (≥ 90% overlap).

Blocks must be:

- **At least 60 characters**, and
- **At least 2 lines**

Otherwise the detector would flag every similar heading (`## Install`
vs `## Installation`) as duplicates and drown the report in noise.

## Dead `@imports`

Scans `@path/to/file.md` references inside Claude Code / Gemini CLI
rules files. An import is flagged as dead if:

- The path is relative and doesn't resolve to an existing file.
- The path looks like an `@import` (has `./`, `../`, or a known file
  extension), we explicitly skip npm-package-style `@scope/package`
  mentions to avoid false positives.

## Update stamps

Lines like `Updated: 2026-11-04`, `Last updated November 2026`, `As of 2026-11`
or `Today is ...` outside code fences. The agent's prompt cache is keyed on the
exact prefix of what it loads, so rewriting a stamp invalidates the cached
prefix from that line on, every time the file is touched. Git already records
when a file changed; keep the stamp out of the file. A date that is never
rewritten (the date of a decision, a verification date) is not flagged: it
costs nothing.

## Embedded bloat

Fenced code blocks of 20 lines or more (10 for data languages such as JSON, SQL
or YAML) and Markdown tables of 8 rows or more. These inflate the per-session
load without adding instructional value. They're content that should live in
source files, docs, or test fixtures.

For code fences, we cross-reference declared symbols against the
project's actual source tree. The search respects `.gitignore` and stops at
2000 files or 8 folders deep:

- If the symbol (e.g. `pub fn handle_request`, `class UserService`)
  **already exists** in `src/`, the fence is flagged as `REMOVE`, 
  replace with a source-file link.
- If the symbol **doesn't exist anywhere**, the fence is flagged as
  `EXTRACT`, copy to a real file, then link to it.

Symbol matching uses a blocklist of generic names (`data`, `result`,
`page`, `value`, `json`, …) to avoid matching on project-agnostic
identifiers.

## Language support for symbol extraction

TypeScript, JavaScript, Python, Rust, Go, Swift. Other languages get
duplicate / dead-ref analysis only, no symbol cross-reference.

## Integration with `trs doctor`

`trs doctor` reports the total token budget of agent-docs in the
current directory and points at `audit-docs`. It turns into a warning when a
file exceeds ~5k tokens.

## Philosophy

`audit-docs` is a user tool, not an agent tool. The agent maintainer
runs it periodically. Typical cadence: after adding a new rules file,
after several rounds of edits, before cutting a release of a product
that ships rules. Not every session, not every commit.

## Output format example

```
trs audit-docs: 2 files, 1.9k tokens total loaded per agent session

  file          tokens    blocks  staleness
  ./CLAUDE.md      1.2k       14  today
  ./AGENTS.md       700        9  12 days ago

⚠ Dead references (1):
  ./CLAUDE.md:38 → ./removed-rules.md (not found)

⚠ Embedded reference content (1 blocks):
  ./CLAUDE.md:78-92  `sql` block (13 lines)
      "SELECT id, email FROM users…"
      → extract to a source file the doc links to

Recommendations:
  - Extract the 1 embedded reference blocks to standalone files
  - Fix or remove the 1 dead reference
```

## See also

- [`trs doctor`](doctor.md): surfaces the warning that points here.
- [`trs output-saver`](output-saver.md): writes the small rules
  block that keeps replies short.
- [`docs/development/agent-integrations.md`](../development/agent-integrations.md): per-agent
  reference for which paths get auto-loaded.
