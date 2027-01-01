//! Help text for exec / inspection commands (run/read/json/
//! benchmark/diff/ingest).

/// Help text for the run command.
pub const RUN_HELP: &str = "\
Execute a command and process its output.

The run command executes a system command and processes its output through
trs reducers for cleaner, more structured output.

USAGE:
    trs run <COMMAND> [ARGS]...

ARGUMENTS:
    <COMMAND>    The command to execute
    [ARGS]...    Arguments to pass to the command

EXAMPLES:
    # Run a command with compact output
    trs run ls -la

    # Run with JSON output
    trs --json run git status

    # Run npm test with structured output
    trs --json run npm test";

/// Help text for the read command.
pub const READ_HELP: &str = "\
Read a file with optional filtering to reduce token consumption.

FILTER LEVELS:
    none        Raw content (default)
    minimal     Strip comments, normalize blank lines
    aggressive  Signatures only: imports, function/class definitions

Data files (JSON, YAML, TOML, XML) are always passed through unmodified.

USAGE:
    trs read <FILE> [OPTIONS]

EXAMPLES:
    trs read src/main.rs                      # Raw content
    trs read src/main.rs -l minimal           # Strip comments
    trs read src/main.rs -l aggressive        # Signatures only
    trs read src/main.rs -l aggressive -N     # Signatures + line numbers
    trs read src/main.rs --tail 50            # Last 50 lines
    trs --json read src/main.rs -l aggressive # JSON output";

/// Help text for the json command.
pub const JSON_HELP: &str = "\
Show JSON structure without values.

Reads JSON from a file or stdin and displays the structure: keys, types,
and array lengths. Reduces large API responses to a compact schema overview.

USAGE:
    trs json [OPTIONS] [FILE]           # stdin without a file

OUTPUT:
    Shows keys with their value types: String, Number, Bool, Null,
    Array[N], Object{N keys}. Long strings show length: String[1024].

EXAMPLES:
    # Inspect a JSON API response
    cat response.json | trs json

    # Inspect with depth limit
    trs json config.json --depth 2

    # From curl output
    curl -s https://api.github.com/users/octocat | trs json

    # JSON schema output
    cat data.json | trs --json json";

/// Help text for the benchmark command.
pub const BENCHMARK_HELP: &str = "\
Benchmark a command showing compression metrics.

Runs a command both raw and through the trs pipeline, then reports
byte reduction, estimated token savings, and execution time.

USAGE:
    trs benchmark <COMMAND> [ARGS]...

OUTPUT:
    Raw output      Original byte count from the command
    Compressed      Byte count after trs processing
    Reduction       Percentage of bytes saved
    Est. tokens     Estimated token count (raw vs compressed)
    Time            Average execution time in milliseconds

EXAMPLES:
    trs benchmark git status
    trs benchmark git log -10 --json
    trs benchmark ls -la --repeat 5
    trs benchmark cargo test --repeat 3 --json";

/// Help text for the diff command.
pub const DIFF_HELP: &str = "\
Show raw vs compact output and exactly what trs dropped.

Runs a command once, captures the raw output and the compacted output
trs produces, then reports the size delta and lists the lines dropped or
collapsed, so you can trust what the agent actually sees.

USAGE:
    trs diff <COMMAND> [ARGS]...

OUTPUT:
    Header          raw vs compact bytes + estimated tokens saved
    Compact         the output the agent receives
    Dropped         lines present in raw but not in the compact output

EXAMPLES:
    trs diff git status
    trs diff cargo test
    trs diff --json git log -10        (flags go before the command)";

/// Help text for the ingest command.
pub const INGEST_HELP: &str = "\
Generate an LLM-ready digest of a project.

Walks the project directory, reads files with optional compression,
and writes a structured markdown digest optimized for AI context windows.
The digest is saved in ~/.trs/ingest/ and only its path is printed: add
--print to get the digest itself on stdout.

USAGE:
    trs ingest [PATH|URL|owner/repo] [OPTIONS]

EXAMPLES:
    trs ingest                              # save a digest of the cwd, print its path
    trs ingest --print                      # the digest on stdout
    trs ingest owner/repo                   # clone via spark, then digest
    trs ingest github.com/o/r               # same, host-prefixed shorthand
    trs ingest https://github.com/o/r --tmp # ephemeral clone, auto-cleanup
    trs ingest --budget 128k                # fit to 128k token context
    trs ingest --changed                    # only uncommitted changes
    trs ingest --changed -l aggressive      # signatures of changed files
    trs ingest --since HEAD~5               # last 5 commits
    trs ingest src/ -e tests -e fixtures    # src/ only, exclude tests
    trs ingest -o digest.md                 # save it in this file instead
    trs ingest --ollama llama3              # LLM-formatted summary
    trs ingest --deps                       # import graph only, no file content
    trs ingest --budget 64k -l minimal      # compressed, budget-fitted

REMOTE INPUT:
    Remote refs accepted: https://... | git@... | github.com/o/r | o/r
    - With spark installed: clones to your spark-managed repos dir (persistent)
    - Without spark (or --tmp): shallow-clone to a tempdir, auto-deleted on exit
    - Local path wins when it exists: 'trs ingest owner/repo' uses ./owner/repo
      if that dir exists, otherwise resolves as a GitHub shorthand

OUTPUT:
    Structured markdown with:
    - Project metadata (files, tokens, compression level)
    - Budget usage (if --budget specified)
    - File tree
    - File contents (with code fences and language tags)
    - Changed file markers (if --changed/--since)

NOTES:
    - Respects .gitignore automatically
    - Skips binary files, lock files, and files >256KB
    - With --ollama: sends digest to local Ollama for a structured summary
      (requires Ollama running at localhost:11434)";
