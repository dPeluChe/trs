//! `trs stats --reads`: the files agents open, and the short section about
//! them in the summary.

use std::path::PathBuf;

use crate::file_reads::{from_claude, from_shell, per_file, totals, Count, Totals};
use crate::read_log::{entries, ReadEntry};
use crate::tracker::seconds_ago;

const DEFAULT_DAYS: u64 = 30;
const DEFAULT_ROWS: usize = 15;

/// `--project` for files: the ones under this folder.
pub(crate) fn project_dir(project: bool) -> Option<PathBuf> {
    project.then(|| std::env::current_dir().unwrap_or_default())
}

pub(crate) fn print_reads(days: Option<u64>, project: bool, limit: Option<usize>, json: bool) {
    let days = days.unwrap_or(DEFAULT_DAYS);
    let since = seconds_ago(days);
    let under = project_dir(project);
    let shell = from_shell(&entries(since, under.as_deref()));
    let tool = crate::doctor_context::claude_dir()
        .map(|dir| from_claude(&dir, since, under.as_deref()))
        .unwrap_or_default();
    let rows = per_file(shell.iter().chain(&tool));
    let (shell, tool) = (totals(&per_file(&shell)), totals(&per_file(&tool)));
    let limit = limit.unwrap_or(DEFAULT_ROWS);
    if json {
        return print_json(days, &shell, &tool, &rows[..limit.min(rows.len())]);
    }
    if rows.is_empty() {
        println!("No file reads in the last {days} days.");
        return;
    }
    println!("trs file reads: last {days} days");
    println!("{}", "=".repeat(60));
    println!(
        "  {:<24} {:>8} {:>8} {:>8}",
        "SOURCE", "READS", "FILES", "AGAIN"
    );
    let both = totals(&rows);
    for (name, t) in [
        ("Shell commands", &shell),
        ("Claude Code's Read tool", &tool),
        ("Both", &both),
    ] {
        println!(
            "  {:<24} {:>8} {:>8} {:>8}",
            name, t.reads, t.files, t.again
        );
    }
    println!();
    println!("  {:>6} {:>6} {:>8}  FILE", "READS", "AGAIN", "SESSIONS");
    println!("{}", "\u{2500}".repeat(60));
    let here = crate::path_display::cwd_prefix();
    for (file, c) in rows.iter().take(limit) {
        println!(
            "  {:>6} {:>6} {:>8}  {}",
            c.reads,
            c.again,
            c.sessions,
            crate::path_display::tilde(file.strip_prefix(&here).unwrap_or(file))
        );
    }
    println!();
    println!("AGAIN is a file the same session had already opened; it may have read other");
    println!("lines, or the file may have changed. Shell reads count from the first run of");
    println!("this trs version. These names stay on this machine.");
    println!();
    println!("More: https://github.com/dPeluChe/trs/blob/main/docs/features/stats.md");
}

fn print_json(days: u64, shell: &Totals, tool: &Totals, rows: &[(String, Count)]) {
    let files: Vec<serde_json::Value> = rows
        .iter()
        .map(|(file, c)| {
            serde_json::json!({
                "file": file,
                "reads": c.reads,
                "again": c.again,
                "sessions": c.sessions,
                "by_read_tool": c.by_tool,
            })
        })
        .collect();
    let doc = serde_json::json!({
        "days": days, "shell": shell, "read_tool": tool, "by_file": files,
    });
    println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
}

/// In the summary: the shell reads only, which need no transcript scan.
pub(crate) fn print_section(days: Option<u64>, noted: &[ReadEntry]) {
    let days = days.unwrap_or(DEFAULT_DAYS);
    let since = seconds_ago(days);
    let mut reads = from_shell(noted);
    reads.retain(|r| r.ts >= since);
    let t = totals(&per_file(&reads));
    if t.reads > 0 {
        println!(
            "\nFile reads by shell commands, last {days} days (run as written, not in the savings):\n  \
             reads: {} · files: {} · again in the same session: {} (detail: trs stats --reads)",
            t.reads, t.files, t.again
        );
    }
}
