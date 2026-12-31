# Other token-saving tools

trs is one of several tools in the shell-output-compression space for
AI agents. This page lists the alternatives we're aware of, for folks
evaluating options or migrating between tools.

We don't link to these projects directly, go search for them if you
want to compare. The list is descriptive, not promotional, and we
update it as new tools appear.

## Alternatives we've analyzed

- **rtk** (Rust Token Killer): another Rust-based CLI proxy for
  shell compression. TOML filter pipeline, SQLite usage tracking,
  dedicated `rtk gain` analytics. Overlaps significantly with trs on
  the core rewrite surface.
- **token-optimizer**: Python scripts shipped as a Claude Code plugin, not a
  global package. It compresses after the command ran, by replacing the
  output in a `PostToolUse` hook, and it also covers reads and MCP results.
- **token-saver**: Python wrapper with a `PreToolUse` hook. Its version 4
  adds local previews of saved output, log grouping and source outlines.
- **ccp** (Claude Code Proxy): proxy-layer approach that sits
  between the agent and the network, compressing responses
  in-flight. Different positioning from per-command rewriters.
- **repomix**: repo → LLM context tool. Overlaps with `trs ingest`
  but focuses on project-digest output rather than per-command
  compression.
- **claw-compactor**: niche compactor for Claude outputs.
- **QMD**: Markdown-focused compressor.
- **Pi Coding Agent**: agent-side rules/prompt compression, not a
  shell wrapper.

## Other approaches we track

Not shell compressors, but they aim at the same bill:

- **pxpipe**: a local proxy that redraws the system prompt, tool docs and old
  history as images, since an image is billed by pixels and not by
  characters. It works on models that read dense pixel text well and its own
  tables show it fails on others (exact IDs misread).
- **TOON** (Token-Oriented Object Notation): a JSON replacement for prompts
  that writes uniform arrays as a table with the field names once. Large
  savings against indented JSON, small or negative against minified JSON on
  nested data.

What we read in both, and what trs takes from it:
[benchmarks, "Other approaches"](../development/benchmarks/README.md#other-approaches-images-and-token-oriented-formats).

## How trs positions itself

- **Rewrites input and output.** Input hooks compress what the agent
  *sees* (`trs rewrite`). The output-saver block compresses what the
  agent *emits*. Most alternatives cover only one side.
- **Eighteen agents supported.** See [`agents.md`](./agents.md).
- **30+ dedicated parsers.** Plus generic compression fallback so
  unknown commands still get cleanup (it saves little: 2-16% measured).
- **Single static binary.** No Node / Python / Ruby runtime. ~4 ms
  startup.

## Installing alongside another tool

`trs init` detects existing competitor hooks in your agent configs
and aborts rather than stacking two compressors on the same command
(that would produce double-compressed garbled output). Resolve the
conflict one of two ways:

```bash
trs init --all --global --replace   # scrub competitor hooks, install trs
trs init --all --global --force     # install alongside (risky, double compression)
```

`--replace` cleanly removes hooks matching the known-competitor list
from the target config before writing the trs hook. The other
compressor's binary stays installed, only its hook wiring is
removed.

See also:
- [`docs/features/init.md`](../features/init.md): collision
  detection mechanics, `@imports` traversal, per-agent behavior.
