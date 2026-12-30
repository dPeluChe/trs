//! `trs stats --reads`: the files agents open, and the short section about
//! them in the summary.

use std::path::Path;

use crate::file_reads::{from_claude, from_shell, per_file, totals, Count, Totals};
use crate::tracker::seconds_ago;

const DEFAULT_DAYS: u64 = 30;
const DEFAULT_ROWS: usize = 15;

fn project_dir(project: bool) -> Option<std::path::PathBuf> {
    project.then(|| std::env::current_dir().unwrap_or_default())
}

pub(crate) fn print_reads(days: Option<u64>, project: bool, limit: Option<usize>, json: bool) {
    let days = days.unwrap_or(DEFAULT_DAYS);
    let since = seconds_ago(days);
    let under = project_dir(project);
    let mut shell = from_shell(since, under.as_deref());
    let mut tool = crate::doctor_context::claude_dir()
        .map(|dir| from_claude(&dir, since, under.as_deref()))
        .unwrap_or_default();
    let sources = [
        ("shell", "Shell commands", totals(&per_file(&mut shell))),
        (
            "read_tool",
            "Claude Code's Read tool",
            totals(&per_file(&mut tool)),
        ),
    ];
    shell.append(&mut tool);
    let rows = per_file(&mut shell);
    let limit = limit.unwrap_or(DEFAULT_ROWS);
    if json {
        return print_json(days, &sources, &rows[..limit.min(rows.len())]);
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
    for (_, name, t) in sources.iter().chain([&("", "Both", both)]) {
        println!(
            "  {:<24} {:>8} {:>8} {:>8}",
            name, t.reads, t.files, t.again
        );
    }
    println!();
    println!("  {:>6} {:>6} {:>8}  FILE", "READS", "AGAIN", "SESSIONS");
    println!("{}", "\u{2500}".repeat(60));
    for (file, c) in rows.iter().take(limit) {
        println!(
            "  {:>6} {:>6} {:>8}  {}",
            c.reads,
            c.again,
            c.sessions,
            crate::path_display::display_path(Path::new(file))
        );
    }
    println!();
    println!("AGAIN is a file the same session had already opened; it may have read other");
    println!("lines, or the file may have changed. Shell reads count from the first run of");
    println!("this trs version. These names stay on this machine.");
    println!();
    println!("More: https://github.com/dPeluChe/trs/blob/main/docs/features/stats.md");
}

fn print_json(days: u64, sources: &[(&str, &str, Totals)], rows: &[(String, Count)]) {
    let mut doc = serde_json::json!({ "days": days });
    for (key, _, t) in sources {
        doc[key] = serde_json::json!({ "reads": t.reads, "files": t.files, "again": t.again });
    }
    doc["by_file"] = rows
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
    println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
}

/// In the summary: the shell reads only, which need no transcript scan.
pub(crate) fn print_section(days: Option<u64>, project: bool) {
    let days = days.unwrap_or(DEFAULT_DAYS);
    let under = project_dir(project);
    let t = totals(&per_file(&mut from_shell(
        seconds_ago(days),
        under.as_deref(),
    )));
    if t.reads > 0 {
        println!(
            "\nFile reads by shell commands, last {days} days (run as written, not in the savings):\n  \
             reads: {} · files: {} · again in the same session: {} (detail: trs stats --reads)",
            t.reads, t.files, t.again
        );
    }
}
