use clap::Subcommand;
use std::path::PathBuf;

use crate::help;

#[path = "commands_parse.rs"]
mod commands_parse;
pub use commands_parse::ParseCommands;

#[path = "commands_args.rs"]
mod commands_args;
pub use commands_args::{
    CleanArgs, IngestArgs, OutputSaverArgs, ReadLevel, ReportKind, StatsArgs, TestRunner,
};

#[derive(Subcommand)]
pub enum Commands {
    /// Execute a command and process its output
    #[command(long_about = help::RUN_HELP)]
    #[command(allow_external_subcommands = true)]
    Run {
        /// The command to execute
        #[arg(required = true)]
        command: String,

        /// Arguments to pass to the command
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,

        /// Capture stdout (default: true, set --capture-stdout=false to inherit)
        #[arg(long, default_missing_value = "true", default_value = "true", num_args = 0..=1)]
        capture_stdout: Option<bool>,

        /// Capture stderr (default: true, set --capture-stderr=false to inherit)
        #[arg(long, default_missing_value = "true", default_value = "true", num_args = 0..=1)]
        capture_stderr: Option<bool>,

        /// Capture execution duration (default: true, set --capture-duration=false to disable)
        #[arg(long, default_missing_value = "true", default_value = "true", num_args = 0..=1)]
        capture_duration: Option<bool>,
    },

    /// Rewrite a command for hook integration (called by AI tool hooks)
    Rewrite {
        /// Attribution label set by the installing hook template (e.g.
        /// `--caller droid`). Shell-agnostic alternative to the POSIX-only
        /// `TRS_AGENT=x` prefix, which PowerShell/cmd can't parse. Named
        /// `--caller` because the global `--agent` output-format flag is
        /// already taken.
        #[arg(long)]
        caller: Option<String>,
        /// Print the stdin command split into its simple commands, one per
        /// line, instead of rewriting it (for plugins that check permissions).
        #[arg(long)]
        segments: bool,
        /// Print `{"rewrite": <command or null>, "segments": [...]}` for the
        /// stdin command: what a plugin needs in one spawn.
        #[arg(long, conflicts_with = "segments")]
        json: bool,
    },

    /// Find missed token savings opportunities in Claude Code history
    Discover {
        /// Scan all projects (default: current project only)
        #[arg(long)]
        all: bool,

        /// Number of days to look back (default: 7)
        #[arg(long, default_value = "7")]
        since: usize,
    },

    /// Install hooks for AI coding tools (claude, gemini, cursor, codex, opencode, kilo, antigravity, agy, droid, devin, pi, vscode, openclaw, hermes, trae, vibe, zed, devin-cli)
    Init {
        /// Tool to configure (claude, gemini, cursor, codex, opencode, kilo, antigravity, agy, droid, devin, pi, vscode, openclaw, hermes, trae, vibe, zed, devin-cli)
        tool: Option<String>,

        /// Install globally (user-level) instead of project-level
        #[arg(short, long)]
        global: bool,

        /// Show current installation status
        #[arg(long)]
        show: bool,

        /// Install hooks for all detected tools
        #[arg(long)]
        all: bool,

        /// Remove competing compressor hooks (rtk, token-optimizer) before
        /// installing trs. Required when a collision is detected.
        #[arg(long)]
        replace: bool,

        /// Install trs even if a competing compressor is already configured.
        /// Risk: double-compression can corrupt command output.
        #[arg(long)]
        force: bool,

        /// Preview the install without writing anything. Lists every file
        /// that would change and the action taken (create / merge / skip).
        #[arg(long)]
        dry_run: bool,
    },

    /// Remove trs hooks / plugins / rules from agent configs.
    ///
    /// Default is interactive: lists what's installed and asks what to
    /// remove. Uninstall scans both global (`~/.tool/`) and project-local
    /// (`./.tool/`) paths, it's symmetric with how `trs init` writes.
    Uninstall {
        /// Uninstall for one tool (claude, gemini, cursor, codex, …).
        tool: Option<String>,

        /// Remove trs from every detected agent.
        #[arg(long)]
        all: bool,

        /// Only remove output-saver blocks (preserve hooks / plugins), of one
        /// agent if you name it.
        #[arg(long = "output-saver")]
        output_saver: bool,

        /// Preview without writing anything.
        #[arg(long)]
        dry_run: bool,

        /// Skip the "are you sure?" prompt. Useful in scripts.
        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

    /// Validate trs installation health (binary, PATH, deps, config)
    Doctor {
        /// Output in JSON format
        #[arg(long)]
        json: bool,

        /// Show what a Claude Code session loads (MCP servers, skills), what
        /// was never used, and what long pauses cost. Reads local transcripts
        #[arg(long)]
        context: bool,

        /// Days of transcripts to look at, with --context
        #[arg(long, default_value_t = 14, requires = "context", value_parser = clap::value_parser!(u64).range(1..))]
        days: u64,
    },

    /// Bundle version + platform + doctor results + recent history +
    /// recent tee logs into one paste-ready report. Useful when you
    /// hit an issue and want to file a bug without manually
    /// collecting every piece. Review the output before sharing, it
    /// includes cwd paths and failing-command output from tee logs.
    #[command(name = "debug-info")]
    DebugInfo {
        /// Write the report to PATH instead of stdout.
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Turn a local diagnostic into something a maintainer can act on.
    /// Both reports are built from your machine, so both print the whole
    /// payload first: home paths become `~` and credential shapes are
    /// masked, but an internal hostname is not something redaction can
    /// detect. Nothing is sent without `--submit` and a confirmation.
    Report {
        #[command(subcommand)]
        kind: ReportKind,
    },

    /// Detect how trs was installed and re-run the matching install path
    /// to pick up the latest release. Supports npm and the curl|sh script;
    /// flags source builds and Homebrew as manual-only. After
    /// a successful binary upgrade, also refreshes hook templates and any
    /// already-installed output-saver blocks. Pass --binary-only to
    /// skip that step.
    Upgrade {
        /// Detect the install method and show what would run without
        /// executing anything.
        #[arg(long)]
        check: bool,

        /// Skip the interactive confirmation prompt. Useful in scripts.
        #[arg(short = 'y', long = "yes")]
        yes: bool,

        /// Upgrade only the binary, skip the hook-template refresh
        /// and output-saver refresh that normally follow.
        #[arg(long)]
        binary_only: bool,
    },

    /// Install a compact output-reduction rules block into agent configs.
    /// trs already compresses what agents see: this does the same job for what
    /// they emit. `trs output-saver` alone lists every agent it supports.
    OutputSaver(OutputSaverArgs),

    /// Benchmark a command showing compression metrics
    #[command(long_about = help::BENCHMARK_HELP)]
    Benchmark {
        /// Command to benchmark
        #[arg(required = true)]
        command: String,

        /// Arguments for the command
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,

        /// Number of iterations
        #[arg(long, default_value = "1")]
        repeat: usize,

        /// Output in JSON format
        #[arg(long)]
        json: bool,
    },

    /// Show raw vs compact output and exactly what trs dropped
    #[command(long_about = help::DIFF_HELP)]
    Diff {
        /// Command to inspect
        #[arg(required = true)]
        command: String,

        /// Arguments for the command
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,

        /// Output in JSON format
        #[arg(long)]
        json: bool,
    },

    /// Generate an LLM-ready digest of a project
    #[command(long_about = help::INGEST_HELP)]
    Ingest(IngestArgs),

    /// Execute command without filtering but track usage
    Raw {
        /// Command and arguments to execute
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        args: Vec<String>,
    },

    /// Parse structured input from stdin or file
    #[command(long_about = help::PARSE_HELP)]
    Parse {
        #[command(subcommand)]
        parser: ParseCommands,
    },

    /// Search for patterns in files (ripgrep-powered)
    #[command(long_about = help::SEARCH_HELP)]
    Search {
        /// Path to search in
        path: PathBuf,

        /// Search pattern (regex supported)
        query: String,

        /// File extension filter (e.g., "rs", "ts")
        #[arg(short = 'e', long)]
        extension: Option<String>,

        /// Case-insensitive search
        #[arg(short, long)]
        ignore_case: bool,

        /// Number of context lines to show around matches
        #[arg(short = 'C', long)]
        context: Option<usize>,

        /// Maximum number of results to return
        #[arg(long)]
        limit: Option<usize>,
    },

    /// Search and replace patterns in files
    #[command(long_about = help::REPLACE_HELP)]
    Replace {
        /// Path to search in
        path: PathBuf,

        /// Search pattern
        search: String,

        /// Replacement string
        replace: String,

        /// File extension filter
        #[arg(short = 'e', long)]
        extension: Option<String>,

        /// Preview changes without modifying files
        #[arg(short, long, visible_alias = "preview")]
        dry_run: bool,

        /// Output only the total replacement count
        #[arg(long)]
        count: bool,
    },

    /// Tail a file with compact log output
    #[command(long_about = help::TAIL_HELP)]
    Tail {
        /// File to tail
        file: PathBuf,

        /// Number of lines to show (supports -N shorthand, e.g., -5 for last 5 lines)
        #[arg(short = 'n', long, default_value = "10", value_name = "N")]
        lines: usize,

        /// Filter for error lines only
        #[arg(short, long)]
        errors: bool,

        /// Follow the file for new lines (streaming mode)
        #[arg(short = 'f', long)]
        follow: bool,
    },

    /// Clean and format text output
    #[command(long_about = help::CLEAN_HELP)]
    Clean(CleanArgs),

    /// Convert HTML to Markdown
    #[command(long_about = help::HTML2MD_HELP)]
    Html2md {
        /// Input HTML file or URL
        input: String,

        /// Output file (stdout if not specified)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Include metadata in JSON format
        #[arg(long)]
        metadata: bool,
    },

    /// Convert plain text to Markdown
    #[command(long_about = help::TXT2MD_HELP)]
    Txt2md {
        /// Input text file (stdin if not specified)
        #[arg(short, long)]
        input: Option<PathBuf>,

        /// Output file (stdout if not specified)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Trim whitespace from text lines
    #[command(long_about = help::TRIM_HELP)]
    Trim {
        /// Input file (stdin if not specified)
        #[arg(short, long)]
        file: Option<PathBuf>,

        /// Trim leading whitespace only
        #[arg(long)]
        leading: bool,

        /// Trim trailing whitespace only
        #[arg(long)]
        trailing: bool,
    },

    /// Check if git repository is in a clean state
    ///
    /// Detects whether the git repository has any uncommitted changes.
    /// A clean repository has:
    /// - No staged changes
    /// - No unstaged changes
    /// - No untracked files
    /// - No unmerged paths (conflicts)
    ///
    /// Exit codes:
    ///   0 - Repository is clean
    ///   1 - Repository has changes (dirty)
    ///   2 - Not a git repository or other error
    ///
    /// Examples:
    ///   trs is-clean                    # Check if repo is clean
    ///   trs is-clean --json             # Output in JSON format
    ///   trs is-clean && git push        # Only push if clean
    #[command(aliases = ["clean?", "repo-clean"])]
    IsClean {
        /// Also check for untracked files (default: true)
        /// Use --check-untracked=false to ignore untracked files
        #[arg(long, default_missing_value = "true", default_value = "true", num_args = 0..=1)]
        check_untracked: Option<bool>,
    },

    /// Manage the trs telemetry history (~/.trs/history.jsonl and its
    /// monthly archives). Use --prune to delete archives older than a
    /// retention window so disk usage stays bounded over time.
    History {
        /// Delete monthly archives older than `--older-than` days.
        /// The active `history.jsonl` is never touched.
        #[arg(long)]
        prune: bool,
        /// Retention window in days, used with `--prune`. Default 90.
        #[arg(long = "older-than", default_value = "90")]
        older_than: u64,
        /// Preview what would be removed without actually deleting.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },

    /// Show token savings statistics
    Stats(StatsArgs),

    /// Read a file with optional filtering (strip comments, signatures-only)
    #[command(long_about = help::READ_HELP)]
    Read {
        /// File to read
        file: PathBuf,

        /// Filter level: minimal (strip comments) or aggressive (signatures only)
        #[arg(short = 'l', long, value_enum, default_value = "none")]
        level: ReadLevel,

        /// Maximum number of lines to show (from start)
        #[arg(short = 'n', long)]
        lines: Option<usize>,

        /// Show last N lines (from end)
        #[arg(short = 't', long)]
        tail: Option<usize>,

        /// Show line numbers
        #[arg(short = 'N', long)]
        line_numbers: bool,
    },

    /// Show JSON structure without values (keys + types + array lengths)
    #[command(long_about = help::JSON_HELP)]
    Json {
        /// Input JSON file (stdin if not specified)
        #[arg(value_name = "FILE")]
        path: Option<PathBuf>,

        /// The same input file, as a flag
        #[arg(short, long, conflicts_with = "path")]
        file: Option<PathBuf>,

        /// Maximum depth to display
        #[arg(short, long)]
        depth: Option<usize>,

        /// Query path to extract (e.g. ".users[0].name", ".[].id")
        #[arg(short, long)]
        query: Option<String>,
    },

    /// Run a command and show only errors and warnings
    #[command(
        long_about = "Run any command and filter output to show only errors and warnings.\n\nExamples:\n  trs err cargo build\n  trs err npm test\n  trs err make all"
    )]
    Err {
        /// Command to run
        #[arg(required = true)]
        command: String,
        /// Arguments for the command
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Audit AI-agent instruction files (CLAUDE.md, AGENTS.md, .windsurfrules,
    /// .devin/rules/*, .cursor/rules/*, .agent/rules/*) for bloat, cross-file duplicates, dead
    /// references, and staleness. Surfaces what's silently inflating every
    /// agent session's context.
    AuditDocs {
        /// Project root to audit (default: current directory).
        #[arg(default_value = ".")]
        path: String,
    },

    /// External command (auto-detected via allow_external_subcommands)
    #[command(external_subcommand)]
    External(Vec<String>),
}
