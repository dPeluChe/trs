use super::common::{CommandContext, CommandError, CommandResult, CommandStats};
use super::types::*;
use crate::{OutputFormat, ParseCommands};

pub(crate) mod aws;
pub(crate) mod brew;
pub(crate) mod bun_format;
pub(crate) mod bun_parse;
pub(crate) mod bun_summary;
pub(crate) mod extra_build;
pub(crate) mod extra_cargo_test;
pub(crate) mod extra_db;
pub(crate) mod extra_download;
pub(crate) mod extra_env;
pub(crate) mod extra_network;
pub(crate) mod extra_system;
pub(crate) mod find;
pub(crate) mod fmt;
pub(crate) mod gh_api;
pub(crate) mod gh_pr;
pub(crate) mod gh_run;
pub(crate) mod gh_view;
pub(crate) mod git_branch;
pub(crate) mod git_commit;
pub(crate) mod git_diff;
pub(crate) mod git_diff_format;
pub(crate) mod git_diff_moved;
pub(crate) mod git_log;
pub(crate) mod git_pull;
pub(crate) mod git_status;
pub(crate) mod git_status_format;
mod go_crash;
pub(crate) mod go_test;
pub(crate) mod gradle;
pub(crate) mod grep;
pub(crate) mod grep_format;
pub(crate) mod jest_format;
pub(crate) mod jest_parse;
pub(crate) mod lint;
pub(crate) mod logs;
pub(crate) mod logs_format;
pub(crate) mod logs_helpers;
pub(crate) mod logs_json;
pub(crate) mod ls;
pub(crate) mod ls_format;
mod ls_links;
pub(crate) mod maven;
pub(crate) mod node_test;
pub(crate) mod npm_format;
pub(crate) mod npm_parse;
pub(crate) mod ollama;
pub(crate) mod pnpm_format;
pub(crate) mod pnpm_parse;
pub(crate) mod pnpm_summary;
pub(crate) mod ps;
mod pytest_coverage;
mod pytest_failures;
pub(crate) mod pytest_format;
pub(crate) mod pytest_parse;
pub(crate) mod python_traceback;
pub(crate) mod sysinfo;
pub(crate) mod test;
pub(crate) mod vitest_format;
pub(crate) mod vitest_parse;

pub(crate) struct ParseHandler;

impl ParseHandler {
    /// Read input from a file or stdin.
    /// Handles both UTF-8 and binary input gracefully by replacing invalid
    /// UTF-8 sequences with the Unicode replacement character.
    pub(crate) fn read_input(file: &Option<std::path::PathBuf>) -> CommandResult<String> {
        use super::common::strip_emojis;
        use std::io::{self, Read};

        let raw = if let Some(path) = file {
            let bytes = std::fs::read(path).map_err(|e| CommandError::IoError(e.to_string()))?;
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            let mut buffer = Vec::new();
            io::stdin()
                .read_to_end(&mut buffer)
                .map_err(|e| CommandError::IoError(e.to_string()))?;
            String::from_utf8_lossy(&buffer).into_owned()
        };

        // Colour codes hide the markers parsers look for (`CARGO_TERM_COLOR=always`
        // read as 0 errors). In an uncoloured diff they are the file's own bytes.
        let own_bytes = raw.starts_with("diff --git ") || raw.contains("\ndiff --git ");
        let plain = if own_bytes {
            raw
        } else {
            super::common::strip_ansi_codes(&raw)
        };
        // Strip emojis by default — they waste tokens and confuse non-Claude LLMs
        Ok(strip_emojis(&plain))
    }

    /// Read input without emoji stripping (for parsers that need emoji context).
    /// Use sparingly — only when emojis carry semantic meaning (e.g., status indicators).
    pub(crate) fn read_input_raw(file: &Option<std::path::PathBuf>) -> CommandResult<String> {
        use std::io::{self, Read};

        if let Some(path) = file {
            let bytes = std::fs::read(path).map_err(|e| CommandError::IoError(e.to_string()))?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        } else {
            let mut buffer = Vec::new();
            io::stdin()
                .read_to_end(&mut buffer)
                .map_err(|e| CommandError::IoError(e.to_string()))?;
            Ok(String::from_utf8_lossy(&buffer).into_owned())
        }
    }

    /// Convert serde_json::Value to pretty-printed JSON string.
    pub(crate) fn json_to_string(value: serde_json::Value) -> String {
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string())
    }

    /// Truncate a string to max_len chars, appending "..." if truncated.
    pub(crate) fn truncate_str(s: &str, max_len: usize) -> String {
        crate::text_util::truncate(s, max_len)
    }

    /// Emit a compressor's result, falling back to the raw input when it
    /// declined the shape OR when it did not actually shrink. Declining is
    /// reported as `<name>-passthrough` so `--stats` shows what trs really
    /// understood rather than claiming a win it did not get.
    ///
    /// The size guard lives here on purpose: it was written three different
    /// ways across three parsers in one release. Use this for parsers whose
    /// product IS fewer bytes (pruning, folding). For parsers whose product
    /// is a reordering, use `emit_restructured`: sorting `du` by size costs
    /// four bytes a row and is still what the caller wanted.
    pub(crate) fn emit_compressed(
        input: &str,
        compressed: Option<String>,
        name: &str,
        ctx: &CommandContext,
    ) -> CommandResult {
        let (out, reducer) = match compressed {
            Some(c) if c.len() < input.len() => (c, name.to_string()),
            _ => (input.to_string(), format!("{name}-passthrough")),
        };
        Self::finish(input, &out, reducer, ctx)
    }

    /// A parser found nothing in output that has something: not an empty answer.
    pub(crate) fn unread(found_nothing: bool, input: &str) -> bool {
        found_nothing && !input.trim().is_empty()
    }

    /// Hand back output the parser could not read. A summary of nothing would
    /// read as "clean" or "no results", which is an answer the output never gave.
    pub(crate) fn emit_unparsed(input: &str, name: &str, ctx: &CommandContext) -> CommandResult {
        let reducer = format!("{name}-passthrough");
        match ctx.format {
            OutputFormat::Json => {
                let out = serde_json::json!({ "output": input }).to_string();
                Self::finish(input, &out, reducer, ctx)
            }
            OutputFormat::Csv | OutputFormat::Tsv => {
                let out = super::common::line_table(ctx.format, input);
                Self::finish(input, &out, reducer, ctx)
            }
            _ => Self::finish(input, input, reducer, ctx),
        }
    }

    fn finish(input: &str, out: &str, reducer: String, ctx: &CommandContext) -> CommandResult {
        crate::parse_out::emit(out);
        if ctx.stats {
            CommandStats::new()
                .with_reducer(reducer)
                .with_input_bytes(input.len())
                .with_output_bytes(out.len())
                .print();
        }
        Ok(())
    }

    /// Emit a parser whose value is the restructuring, not the byte count.
    /// `du` sorts by size and adds a total, `pgrep` groups pids under one
    /// command line: both can be LONGER than their input and still be the
    /// answer. Guarding those on size hands back the raw output and throws
    /// the ordering away, which is the whole reason the parser exists.
    pub(crate) fn emit_restructured(
        input: &str,
        restructured: Option<String>,
        name: &str,
        ctx: &CommandContext,
    ) -> CommandResult {
        let (out, reducer) = match restructured {
            Some(c) => (c, name.to_string()),
            None => (input.to_string(), format!("{name}-passthrough")),
        };
        Self::finish(input, &out, reducer, ctx)
    }

    /// Format a byte size into a human-readable string (e.g. 1.2K, 3.5M).
    pub(crate) fn format_human_size(bytes: u64) -> String {
        if bytes < 1024 {
            format!("{}B", bytes)
        } else if bytes < 1024 * 1024 {
            format!("{:.1}K", bytes as f64 / 1024.0)
        } else if bytes < 1024 * 1024 * 1024 {
            format!("{:.1}M", bytes as f64 / (1024.0 * 1024.0))
        } else if bytes < 1024 * 1024 * 1024 * 1024 {
            format!("{:.1}G", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
        } else {
            format!("{:.1}T", bytes as f64 / 1024.0f64.powi(4))
        }
    }
}

impl CommandHandler for ParseHandler {
    type Input = ParseCommands;

    fn execute(&self, input: &Self::Input, ctx: &CommandContext) -> CommandResult {
        // No columns of its own: the input lines are the rows, unfolded.
        if ctx.format.is_table() && !input.has_table() {
            let text = Self::read_input(&input.file().map(std::path::Path::to_path_buf))?;
            let out = super::common::line_table(ctx.format, &text);
            return Self::finish(&text, &out, "line-table".to_string(), ctx);
        }
        match input {
            ParseCommands::GitStatus { file, count } => Self::handle_git_status(file, count, ctx),
            ParseCommands::GitDiff { file } => Self::handle_git_diff(file, ctx),
            ParseCommands::GitLog { file, truncate } => Self::handle_git_log(file, *truncate, ctx),
            ParseCommands::Aws { file } => Self::handle_aws(file, ctx),
            ParseCommands::GitBranch { file } => Self::handle_git_branch(file, ctx),
            ParseCommands::Ls { file, operands } => Self::handle_ls(file, operands, ctx),
            ParseCommands::Grep { file } => Self::handle_grep(file, ctx),
            ParseCommands::Find { file } => Self::handle_find(file, ctx),
            ParseCommands::Test { runner, file } => Self::handle_test(runner, file, ctx),
            ParseCommands::Logs { file } => Self::handle_logs(file, ctx),
            ParseCommands::Tree { file } => Self::handle_tree(file, ctx),
            ParseCommands::DockerPs { file } => Self::handle_docker_ps(file, ctx),
            ParseCommands::DockerLogs { file } => Self::handle_docker_logs(file, ctx),
            ParseCommands::Ping { file } => Self::handle_ping(file, ctx),
            ParseCommands::Brew { file } => Self::handle_brew(file, ctx),
            ParseCommands::PythonTraceback { file } => Self::handle_python_traceback(file, ctx),
            ParseCommands::Ps { file } => Self::handle_ps(file, ctx),
            ParseCommands::GhApi { file } => Self::handle_gh_api(file, ctx),
            ParseCommands::Ollama { file } => Self::handle_ollama(file, ctx),
            ParseCommands::Du { file } => Self::handle_du(file, ctx),
            ParseCommands::Lsof { file } => Self::handle_lsof(file, ctx),
            ParseCommands::Pgrep { file } => Self::handle_pgrep(file, ctx),
            ParseCommands::Deps { file } => Self::handle_deps(file, ctx),
            ParseCommands::Install { file } => Self::handle_install(file, ctx),
            ParseCommands::Build { file } => Self::handle_build(file, ctx),
            ParseCommands::Env { file } => Self::handle_env(file, ctx),
            ParseCommands::Wc { file } => Self::handle_wc(file, ctx),
            ParseCommands::Download { file } => Self::handle_download(file, ctx),
            ParseCommands::GhPr { file } => Self::handle_gh_pr(file, ctx),
            ParseCommands::GhIssue { file } => Self::handle_gh_issue(file, ctx),
            ParseCommands::GhRun { file } => Self::handle_gh_run(file, ctx),
            ParseCommands::GhPrChecks { file } => Self::handle_gh_pr_checks(file, ctx),
            ParseCommands::GhRunView { file } => Self::handle_gh_run_view(file, ctx),
            ParseCommands::GhPrView { file } => {
                Self::handle_gh_view(file, ctx, gh_view::ViewKind::Pr)
            }
            ParseCommands::GhIssueView { file } => {
                Self::handle_gh_view(file, ctx, gh_view::ViewKind::Issue)
            }
            ParseCommands::CargoTest { file } => Self::handle_cargo_test(file, ctx),
            ParseCommands::GoTest { file } => Self::handle_go_test(file, ctx),
            ParseCommands::Maven { file } => Self::handle_maven(file, ctx),
            ParseCommands::Gradle { file } => Self::handle_gradle(file, ctx),
            ParseCommands::Lint { file } => Self::handle_lint(file, ctx),
            ParseCommands::Db { file } => Self::handle_db(file, ctx),
            ParseCommands::GitPull { file } => Self::handle_git_pull(file, ctx),
            ParseCommands::GitCommit { file } => Self::handle_git_commit(file, ctx),
            ParseCommands::Fmt { file } => Self::handle_fmt(file, ctx),
        }
    }
}
