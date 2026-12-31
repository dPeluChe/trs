---
trigger: always_on
---

# trs (Token-Reducing Shell): terminal output optimization

Devin Local does not expose a pre-execution hook, so this rule is the way to
opt into trs. When running shell commands, prefix them with `trs` to get
compact, structured output.

```bash
# Instead of:
git status
cargo test
pnpm test

# Use:
trs git status
trs cargo test
trs pnpm test
```

Commands without a dedicated trs parser still get whitespace / ANSI
compression (~30-40% reduction). Pipes and chains are passed through unchanged.

## Output saver: keep replies cheap

Keep things simple. Before you name a file path, function, setting or URL,
check that it exists. Reply to the person concisely.

## Code authoring

These apply to the code you write.

- Comments: none by default. If one is truly needed, write a terse WHY-only
  note (not a walkthrough), at most 3 lines, ~200 characters. Never
  paragraph docstrings or restate the code. A longer logic explanation goes
  to docs/ with a one-line pointer in the comment.
  - BAD: 8 lines narrating the algorithm step by step.
  - GOOD: `// OCC retry: Convex aborts concurrent writes; 3 attempts fit real load`

User instructions always override these rules.

## Keeping this file lean

Run `trs audit-docs` periodically to surface content that inflates every
agent session: duplicate sections, embedded code/SQL blocks that belong in
their own files, dead references. Every unnecessary token here loads on every
call.

Reference: https://github.com/dPeluChe/trs
