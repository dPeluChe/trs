# Where agent tokens go, and what trs could still cut

Research of 2026-12-08, to review on 2026-12-18. Data: one developer's Claude
Code transcripts (`~/.claude/projects`, subagents included), last 30 days,
mostly Opus 5.5. Only ratios are published here; rerun
`scripts/context-cost.py` on your own transcripts before deciding.

## 1. The bill is re-reading, not new input

| Input type | Share of input | Share of cost (Opus 5.5 prices) |
|---|---|---|
| Cache read (0.05x) | 98.1% | ~49% |
| Cache write, 1h TTL (2x) | 1.9% | ~38% |
| Uncached input | 0% | 0% |
| Output | | ~13% |

Claude Code already caches almost everything; there is no cache switch left to
flip, and a shell hook never sees the API request. What the cache changes is
the value of a cut: a token in the conversation is written once and re-read on
every later turn, on average 51 times (cache reads / cache writes). A token trs removes
saves about 2 + 51 x 0.05 = **4.5x its input price**, and more the earlier in a
long session it lands. trs reports savings at 1x today.

### Cache rebuilds

Most cache writes are full rebuilds of the context. By cause:

| Cause | Share of tokens rewritten |
|---|---|
| Session resumed after more than 1h idle | 71% |
| Subagent start | 8% |
| Compaction | 8% |
| Model switch | 6% |
| Idle 5 to 60 min | 5% |

Resuming idle sessions is about a quarter of the month's cost. That is a habit
(compact or hand off before leaving a big session), not something trs can
prevent.

## 2. What fills the context

Tool output text in 30 days, by source:

| Source | Share | Note |
|---|---|---|
| Bash (after trs) | 78% | in main sessions sed 25%, grep 14%, cat 11% of Bash: reading code through the shell |
| Read tool, text | 12% | plus screenshots, token cost not measured |
| MCP servers | ~6% | JSON, trs never sees it |
| Agent (subagent reports) | 2% | |

Also in the context (main sessions only, measured separately):

- Background-task notifications: ~3k chars each (harness preamble plus task
  output), about as much text as the Read tool's.
- Instruction files re-injected on resume and compaction: about the same again.
- Static prefix at session start (system prompt, tools, MCP instructions,
  skills, CLAUDE.md): median 52k tokens, p90 61k. Re-read on every request,
  it is roughly 17% of all cache reads.

**Repeats.** 18.7% of Bash/Read/Grep output characters are byte-identical to
an output already in the same context since the last compaction. By source:
`cat` 22%, Read/Grep tools 17%, `sed -n` 17%, `grep` 11% of the repeated
characters: the agent re-reading code that did not change.

## 3. Ideas, ranked

### A. Repeated-output marker (trs-owned, highest value). Done in #346

Shipped for Claude Code: see "Repeated output" in
[init.md](../features/init.md). What follows is the pre-build analysis.

When the same command returns byte-identical output in the same agent context,
print a one-line marker instead (`[trs] unchanged since 14:02, same output as
before`), keeping the full text one `trs` command away as today.

- Size: the Bash part trs sees (cat/sed/grep) is about half of all repeats,
  before the 4.5x multiplier. Read/Grep tool repeats need idea C.
- Lossless only while the earlier output is still in the context. Must reset
  on compaction (Claude Code `PreCompact` / `SessionStart` with source
  `compact`) and be keyed per agent context, since a subagent never saw its
  parent's outputs.
- Open questions to verify before building: does the rewrite hook get the
  session and subagent ids it needs; what Codex and the other agents expose for
  compaction (start Claude Code-only if they expose nothing); does the model
  accept the marker or re-run the command a different way to get the text.
- Fits the output-truth invariant: the marker states a fact, exit status
  untouched.

### B. Context audit in `trs doctor` (read-only, cheap)

Report the static prefix: MCP servers and how often each was used in 30 days,
skills listed, size of CLAUDE.md and imported files. The saving is the user's
action (disable unused servers), but research on compression gateways
(arXiv 2609.22114) found filtering tool schemas to be the only lever that was
positive in every A/B run, linear in turns. Same report can carry the rebuild
table above (resumes after 1h, their cost).

### C. Compress MCP and Read output through PostToolUse

Claude Code documents `updatedToolOutput` for all tools since v2.1.121, but
open issues (anthropics/claude-code #65403, #67442, #68951) report it ignored
for built-in tools. Must be tested on the installed version (2.1.339) before
any work. If it works, MCP JSON (~6% of tool text) is the target, with trs's
existing JSON compaction, plus Read repeats from idea A. Lossy summaries are out: the replacement is the only
copy kept in the transcript.

### D. Cache-aware savings in `trs stats` (presentation)

Weight each saved token by the read multiplier measured from the user's own
transcripts instead of 1x. Does not save anything; makes the reported saving
match the bill. Already filed in TASK_TODO.

## 4. Considered and not recommended

- **Model-based compression or summaries of outputs.** Costs extra calls, lossy,
  and single-shot benchmark quality does not translate into multi-turn savings
  (arXiv 2609.22114).
- **Pruning old tool results from history.** Needs control of the outgoing
  request, which only the harness has; measured savings in research setups
  (arXiv 2611.12122, 23% average) come from an interposition layer, not a hook.
- **Tool-call batching.** Fewer steps, but cost rose 2% in the same study.

## 5. Habits, outside trs

- Compact or hand off before leaving a large session for more than an hour.
- Prefer text snapshots over screenshots when a page's text is enough.
- Fewer background-task wake-ups (each one injects ~3k chars).

## How the numbers were produced

`scripts/context-cost.py [days]`, read-only, over the transcripts, deduplicating requests by message id: usage
fields (`cache_read_input_tokens`, `cache_creation`), tool_use/tool_result
pairs by tool name, a rebuild is a request whose cache write is over 20k tokens
and larger than its read, causes from the gap to the previous request, model
change, compaction markers and subagent files. Repeats are SHA-1 of outputs of
300+ chars, reset at each compaction marker.
