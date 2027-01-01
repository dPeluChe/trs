//! Argument structs and value enums for `Commands`, kept out of commands.rs:
//! a clap enum cannot span files, but its variants' fields can.

use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Args)]
pub struct OutputSaverArgs {
    /// Act on one agent, such as claude or codex. Omit to act on every one
    /// that is detected: `trs output-saver` alone lists them all.
    #[arg(value_name = "AGENT")]
    pub tool: Option<String>,

    /// Write the rules block into the target config(s) (default is a
    /// read-only check that prints what would change).
    #[arg(long)]
    pub install: bool,

    /// Remove a previously installed output-saver block.
    #[arg(long)]
    pub remove: bool,

    /// Print the rules block to stdout and exit, useful for piping
    /// into a custom location.
    #[arg(long)]
    pub print: bool,

    /// Re-install the block only where it's already present. Skips
    /// agents that don't have it yet (no new installs). Intended
    /// for version bumps: picks up template changes without
    /// surprising users who haven't opted in.
    #[arg(long)]
    pub refresh: bool,

    /// Verify each agent's installed block byte-matches the current
    /// canonical text. Reports per-agent: loaded / drifted (stale,
    /// run --refresh) / not installed. Use after `trs upgrade` to
    /// confirm every agent picked up the new rules.
    #[arg(long)]
    pub verify: bool,
}

#[derive(Args)]
pub struct IngestArgs {
    /// Project path (default: current directory)
    #[arg(default_value = ".")]
    pub path: String,

    /// List saved digests instead of generating
    #[arg(long)]
    pub list: bool,

    /// Read a saved digest (by project name, or current repo if omitted)
    #[arg(long)]
    pub read: Option<Option<String>>,

    /// Compression level: full, minimal, aggressive
    #[arg(short, long, default_value = "minimal", hide_possible_values = true)]
    pub level: crate::ingest::IngestLevel,

    /// Token budget (e.g. 128k, 64000)
    #[arg(short, long, value_parser = crate::main_args::parse_token_budget)]
    pub budget: Option<usize>,

    /// Only include files with uncommitted changes
    #[arg(long)]
    pub changed: bool,

    /// Only include files changed since a git ref (e.g. HEAD~5, main)
    #[arg(long)]
    pub since: Option<String>,

    /// Exclude paths containing this pattern (repeatable)
    #[arg(short, long)]
    pub exclude: Vec<String>,

    /// Save the digest in this file instead of ~/.trs/ingest/
    #[arg(short, long)]
    pub output: Option<String>,

    /// Format digest with local Ollama model (e.g. llama3, mistral)
    #[arg(long)]
    pub ollama: Option<String>,

    /// Output only the import/dependency graph (no file content)
    #[arg(long)]
    pub deps: bool,

    /// Only include files changed since the last ingest (uses stored HEAD)
    #[arg(long)]
    pub since_last: bool,

    /// Skip regeneration if HEAD unchanged since last ingest (use cached digest)
    #[arg(long)]
    pub fresh: bool,

    /// Force regeneration even if HEAD unchanged (disables --fresh)
    #[arg(long)]
    pub force: bool,

    /// Print digest contents to stdout instead of just the path
    #[arg(long)]
    pub print: bool,

    /// Warn on stderr when digest exceeds N tokens (accepts "40k", "200k"). 0 disables.
    #[arg(long, default_value = "40k", value_parser = crate::main_args::parse_token_budget)]
    pub warn_at: usize,

    /// Emit a flat symbol → file index after the Structure tree
    #[arg(long)]
    pub symbols: bool,

    /// Emit a self-contained visual HTML report (structure, LOC by module,
    /// interactive dependency graph, oversized files) instead of markdown.
    #[arg(long)]
    pub html: bool,

    /// Flag files over N lines in the report (default 500). Only meaningful
    /// with --html.
    #[arg(long)]
    pub max_loc: Option<usize>,

    /// For URL/remote input: shallow-clone into a tempdir (not saved).
    /// Ignored when the input is a local path.
    #[arg(long)]
    pub tmp: bool,
}

#[derive(Args)]
pub struct CleanArgs {
    /// Input file (stdin if not specified)
    #[arg(short, long)]
    pub file: Option<PathBuf>,

    /// Remove ANSI escape codes
    #[arg(long)]
    pub no_ansi: bool,

    /// Collapse repeated blank lines
    #[arg(long)]
    pub collapse_blanks: bool,

    /// Collapse repeated lines
    #[arg(long)]
    pub collapse_repeats: bool,

    /// Trim whitespace from lines
    #[arg(long)]
    pub trim: bool,
}

#[derive(Args)]
pub struct StatsArgs {
    /// Show recent command history
    #[arg(long, short = 'H')]
    pub history: bool,
    /// Filter to current project only
    #[arg(long, short)]
    pub project: bool,
    /// Output format (text or json)
    #[arg(long)]
    pub json: bool,
    /// Only consider the last N days. Defaults to 30 for --gaps, whose
    /// job is "what should I fix now", a fixed parser has to age out of
    /// it. The summary keeps lifetime totals unless this is passed.
    #[arg(long)]
    pub days: Option<u64>,
    /// Break down totals by AI agent. Detected via the TRS_AGENT env var
    /// injected by hook/plugin templates; rules-based agents
    /// (codex, antigravity, devin) show as "(untagged)".
    #[arg(long = "by-agent")]
    pub by_agent: bool,
    /// Group commands by what they are for: read, search, git, build,
    /// script, write, network, system. Add --by-agent to compare agents.
    #[arg(long = "by-category")]
    pub by_category: bool,
    /// Aggregate by normalised command family (git diff, cargo test,
    /// npm run lint…), strips paths and flags, groups variants.
    #[arg(long = "by-command")]
    pub by_command: bool,
    /// The files agents open and how often, shell reads and Claude Code's
    /// Read tool. Last 30 days unless --days says otherwise.
    #[arg(long)]
    pub reads: bool,
    /// Coverage analysis: which commands pass through with poor
    /// compression vs which have effective parsers. Use `--json`
    /// to share a report for parser-gap requests.
    #[arg(long)]
    pub coverage: bool,
    /// Number of rows to show. Applies to `--history` (default 20)
    /// and to the summary's Top Commands table (default 15).
    #[arg(long, short = 'n')]
    pub limit: Option<usize>,
}

/// Filter level for `trs read`
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReadLevel {
    /// No filtering: raw content
    None,
    /// Strip comments, normalize blank lines
    Minimal,
    /// Signatures only: imports + definitions
    Aggressive,
}

/// Supported test runners
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TestRunner {
    /// Python pytest
    Pytest,
    /// JavaScript Jest
    Jest,
    /// JavaScript Vitest
    Vitest,
    /// npm test
    Npm,
    /// pnpm test
    Pnpm,
    /// bun test
    Bun,
}

/// Which report `trs report` builds.
#[derive(Subcommand, Debug, Clone)]
pub enum ReportKind {
    /// Which commands trs sees often and compresses badly. This is the
    /// input a parser request needs, so it is worth sending after a week
    /// of normal work rather than on day one.
    Coverage {
        /// Window in days (default 30).
        #[arg(long)]
        days: Option<u64>,
        /// Write the report to PATH instead of a temp file.
        #[arg(short, long)]
        output: Option<String>,
        /// Offer to open a PUBLIC GitHub issue after you confirm.
        #[arg(long)]
        submit: bool,
    },
    /// Version, platform, doctor results and recent history, in the shape
    /// a maintainer can read without a round trip.
    Bug {
        /// One line on what happened. Prefills the issue body.
        #[arg(short, long)]
        summary: Option<String>,
        /// Write the report to PATH instead of a temp file.
        #[arg(short, long)]
        output: Option<String>,
        /// Offer to open a PUBLIC GitHub issue after you confirm.
        #[arg(long)]
        submit: bool,
    },
}
