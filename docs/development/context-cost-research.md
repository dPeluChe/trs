# Where agent tokens go, and what trs could still cut

First written 2026-12-08, measured again 2026-12-30. Data: one developer's
Claude Code transcripts (`~/.claude/projects`, subagents included), mostly
Opus. Only ratios are published here; run `scripts/context-cost.py` on your own
transcripts before deciding.

**Corrected on 2026-12-30.** The first version said 18.7% of outputs repeated
an earlier one byte for byte. That was a counting error: a resumed session
writes its history into the file again, and the script counted each copy as a
repeat. Counted once, repeats are **0.01%**, in line with the 0.04% that
[the benchmarks](benchmarks/README.md#rereads-measured-not-built) already had.
Output tokens were also undercounted, because only the first of the lines that
make up a reply was read.

## 1. The bill

Last 30 days, 101,637 requests, prices relative to one uncached input token:

| Part | Price | Share of cost |
|---|---|---|
| Cache read | 0.05x | 41% |
| Cache write | 2x (1h), 1.25x (5 min) | 40% |
| Output | 5x | 19% |
| Uncached input | 1x | 0% |

Claude Code already caches almost everything, and a shell hook never sees the
API request. A token in the conversation is written once and re-read about 34
times (cache reads / cache writes), so one that trs removes saves about
2 + 34 x 0.05 = **3.7x its input price**, and more the earlier it lands.
`trs stats` reports it at 1x.

### Full cache rebuilds

| Cause | Share of total cost |
|---|---|
| Compaction | 6.7% |
| Session resumed after more than 1h idle | 6.1% |
| Subagent start | 2.9% |
| Idle 5 to 60 min | 1.4% |
| Model switch | 1.0% |

The resumes are a habit (compact or hand off before leaving a big session), not
something trs can prevent.

## 2. What the money carries

Each request's cost split over what was in its context, 14 days, 36,312
requests. A one-off estimate (sizes from characters), so read it as a ranking:

| Content | Share of total cost |
|---|---|
| Shell output, mostly file reads | 24% |
| Model output, reasoning included | 21% |
| Kept or loaded again after a compaction | 17% |
| Session start: system prompt, tools, skills, MCP, `CLAUDE.md` | 11% |
| Commands and scripts the model wrote, still in context | 7% |
| Read tool | 2% |
| MCP results | 1% |
| Not identified, and the rest | 17% |

More than half of the cost (57%) is in requests with over 200k tokens of
context. A session starts at a median of 51k tokens, a subagent at 37k.

### Shell output by command shape

Bash is 81% of tool output text. A random sample of 6,000 of 43,792 commands,
sorted with trs's own `trs rewrite`:

| Shape | Share of shell output |
|---|---|
| Chain (`;`, `&&`, several lines), with or without pipes | 74% |
| Heredoc | 10% |
| Loop or `if` | 8% |
| One plain command | 4.5% |
| One command with a pipe | under 2% |
| Rewritten by trs today | 1% |

`cat` and `sed` reading files are about 57% of shell output. Replaying saved
outputs through trs gives what a rewrite of the rest could save:

- plain commands inside chains: 0.55% of shell output (95% interval 0.4 to 0.7);
- commands with a pipe: 1.5% (1.2 to 1.8).

Together that is about 0.5% of the bill. Heredocs and loops were not estimated.

## 3. What to do with it

| Idea | Possible saving | Decision |
|---|---|---|
| Report what a session loads and what is never used: MCP servers, skills, pauses | About 1% for unused MCP and skills (5k tokens of a 51k start here), up to 6% for the pauses; the user acts on it | Build, in `trs doctor --context` |
| Read less of large files (outputs over 10 KB are 71% of the text read) | 2% if agents read 10% less | Needs an A/B: reply rules failed every test so far |
| Compact earlier | Unknown: a compaction costs too | Needs a test |
| Rewrite pipes and chains | 0.5% | No: each attempt broke something (#162, #315, #370) |
| Compress MCP and Read results in a PostToolUse hook | Under 1% | No |
| Mark repeats behind pipes and chains | 0.01% of the text | No. The marker for plain commands (#346) stays: it is correct, and rarely fires |
| Weight the savings in `trs stats` by re-reads | None, presentation only | Later |

This is one developer on Claude Code, whose agents chain most commands. An
agent that runs plain commands gets more from trs; that was not measured here.

## 4. Considered and not recommended

- **Model-based compression or summaries of outputs.** Costs extra calls, lossy,
  and single-shot benchmark quality does not translate into multi-turn savings
  (arXiv 2609.22114).
- **Pruning old tool results from history.** Needs control of the outgoing
  request, which only the harness has; measured savings in research setups
  (arXiv 2611.12122, 23% average) come from an interposition layer, not a hook.
- **Tool-call batching.** Fewer steps, but cost rose 2% in the first study.

## 5. Habits, outside trs

- Compact or hand off before leaving a large session for more than an hour.
- Turn off MCP servers and skills you do not use.
- Prefer text snapshots over screenshots when a page's text is enough.

## How the numbers were produced

Section 1, the tool output shares and the repeats: `scripts/context-cost.py
[days]`, read-only, with every request, call and compaction counted once by its
id. A rebuild is a request whose cache write is over 20k tokens and larger than
its read. Repeats are SHA-1 of outputs of 300+ characters, reset at each
compaction. The rest of section 2 came from throwaway scripts on the same
transcripts, 2026-12-30.
