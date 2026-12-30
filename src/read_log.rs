//! The files an agent's shell commands open (`cat`, `sed -n`...). trs leaves
//! those commands as written, so the hook notes them here for `trs stats`:
//! `~/.trs/reads/YYYY-MM.jsonl`, this month and the one before. Never reported.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::text_util::cmd_basename;
use crate::tracker::HistoryEntry;

const READERS: &[&str] = &[
    "awk", "bat", "cat", "head", "less", "nl", "sed", "tac", "tail",
];
const MONTHS_KEPT: usize = 2;

pub(crate) fn is_reader(prog: &str) -> bool {
    READERS.contains(&prog)
}

/// One reading command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ReadEntry {
    pub ts: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// `<session>` or `<session>.<subagent>`, when the agent says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctx: Option<String>,
    pub files: Vec<String>,
}

impl ReadEntry {
    /// For the category views: a read trs did not run has no size.
    pub(crate) fn into_history(self) -> HistoryEntry {
        HistoryEntry {
            ts: self.ts,
            cmd: "cat".into(),
            in_bytes: 0,
            out_bytes: 0,
            saved_pct: 0,
            ms: 0,
            cwd: String::new(),
            agent: self.agent,
            bypass: None,
            ok: None,
            ptr: None,
        }
    }
}

fn dir() -> Option<PathBuf> {
    crate::tracker::trs_dir().map(|d| d.join("reads"))
}

/// Hook side; best effort, like the history.
pub(crate) fn note(cmd: &str, envelope: &serde_json::Value, agent: &str) {
    let cwd = match envelope["cwd"].as_str() {
        Some(cwd) => PathBuf::from(cwd),
        None => std::env::current_dir().unwrap_or_default(),
    };
    let reads = files_read(cmd, &cwd);
    if reads.is_empty() {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let ctx = crate::repeat_output::context_key(envelope);
    let lines: String = reads
        .into_iter()
        .filter_map(|files| {
            let entry = ReadEntry {
                ts: now,
                agent: Some(agent.to_string()),
                ctx: ctx.clone(),
                files,
            };
            Some(serde_json::to_string(&entry).ok()? + "\n")
        })
        .collect();
    if let Some(dir) = dir() {
        append(&dir, now, &lines);
    }
}

fn append(dir: &Path, now: u64, lines: &str) {
    let path = dir.join(format!("{}.jsonl", crate::tracker::month_key_from_ts(now)));
    if !path.exists() {
        let _ = std::fs::create_dir_all(dir);
        for old in months(dir).iter().rev().skip(MONTHS_KEPT - 1) {
            let _ = std::fs::remove_file(old);
        }
    }
    if let Ok(mut file) = crate::tracker::open_user_only(&path) {
        let _ = file.write_all(lines.as_bytes());
    }
}

/// The month files, oldest first; any other file in the folder is not ours.
fn months(dir: &Path) -> Vec<PathBuf> {
    let is_month = |p: &PathBuf| {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        p.extension().is_some_and(|e| e == "jsonl")
            && stem.len() == 7
            && stem.bytes().enumerate().all(|(i, b)| match i {
                4 => b == b'-',
                _ => b.is_ascii_digit(),
            })
    };
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(is_month)
        .collect();
    out.sort();
    out
}

/// Entries from `since` on; with `under`, only the files inside that folder.
pub(crate) fn entries(since: u64, under: Option<&Path>) -> Vec<ReadEntry> {
    let Some(dir) = dir() else { return Vec::new() };
    let mut out = Vec::new();
    for path in months(&dir) {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        out.extend(
            text.lines()
                .filter_map(|l| serde_json::from_str::<ReadEntry>(l).ok())
                .filter(|e| e.ts >= since),
        );
    }
    if let Some(root) = under {
        for e in &mut out {
            e.files.retain(|f| Path::new(f).starts_with(root));
        }
        out.retain(|e| !e.files.is_empty());
    }
    out
}

/// The files each reading command of `cmd` opens. A name the shell builds
/// (`$f`, `*.md`) is unknown here, so that command is not counted.
fn files_read(cmd: &str, cwd: &Path) -> Vec<Vec<String>> {
    if !READERS.iter().any(|r| cmd.contains(r)) {
        return Vec::new();
    }
    let mut dir = cwd.to_path_buf();
    let mut out = Vec::new();
    for words in crate::shell_lex::commands_without_outputs(cmd) {
        let words = crate::rewrite_paths::without_env(&words);
        let Some(prog) = words.first().map(|w| cmd_basename(w)) else {
            continue;
        };
        if prog == "cd" {
            dir = absolute(&dir, words.get(1).map_or("~", String::as_str));
            continue;
        }
        let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
        if !is_reader(prog) || crate::command_category::edits_in_place(prog, &args) {
            continue;
        }
        let mut files: Vec<String> = crate::rewrite_paths::file_args(words)
            .map(|word| absolute(&dir, word))
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        files.dedup();
        if !files.is_empty() {
            out.push(files);
        }
    }
    out
}

fn absolute(dir: &Path, word: &str) -> PathBuf {
    let home = word
        .strip_prefix('~')
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
        .zip(crate::tracker::home_dir());
    match home {
        Some((rest, home)) => crate::rewrite_paths::normalized(&home, rest.trim_start_matches('/')),
        None => crate::rewrite_paths::normalized(dir, word),
    }
}

#[cfg(test)]
#[path = "read_log_tests.rs"]
mod tests;
