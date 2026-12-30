//! Which files agents open and how often: the hook's log of shell reads plus,
//! for Claude Code, the Read tool calls in its transcripts.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// One file opened once.
#[derive(Debug, Clone)]
pub(crate) struct FileRead {
    pub ts: u64,
    pub file: String,
    pub ctx: Option<String>,
    /// The agent's own Read tool, not a shell command.
    pub by_tool: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Count {
    pub reads: usize,
    /// Reads of a file the same session had already opened.
    pub again: usize,
    pub by_tool: usize,
    pub sessions: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Totals {
    pub reads: usize,
    pub files: usize,
    pub again: usize,
}

/// Per file, most read first.
pub(crate) fn per_file(reads: &mut [FileRead]) -> Vec<(String, Count)> {
    reads.sort_by_key(|r| r.ts);
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    let mut files: HashMap<&str, Count> = HashMap::new();
    for r in reads.iter() {
        let count = files.entry(&r.file).or_default();
        count.reads += 1;
        count.by_tool += usize::from(r.by_tool);
        if let Some(ctx) = &r.ctx {
            match seen.insert((ctx, &r.file)) {
                true => count.sessions += 1,
                false => count.again += 1,
            }
        }
    }
    let mut rows: Vec<(String, Count)> = files
        .into_iter()
        .map(|(file, count)| (file.to_string(), count))
        .collect();
    rows.sort_by(|(a, x), (b, y)| y.reads.cmp(&x.reads).then_with(|| a.cmp(b)));
    rows
}

pub(crate) fn totals(rows: &[(String, Count)]) -> Totals {
    Totals {
        reads: rows.iter().map(|(_, c)| c.reads).sum(),
        files: rows.len(),
        again: rows.iter().map(|(_, c)| c.again).sum(),
    }
}

pub(crate) fn from_shell(since: u64, under: Option<&Path>) -> Vec<FileRead> {
    crate::read_log::entries(since, under)
        .into_iter()
        .flat_map(|e| {
            let (ts, ctx) = (e.ts, e.ctx);
            e.files.into_iter().map(move |file| FileRead {
                ts,
                file,
                ctx: ctx.clone(),
                by_tool: false,
            })
        })
        .collect()
}

/// The Read tool calls of Claude Code. A resumed session copies its history,
/// ids included, so each id counts once.
pub(crate) fn from_claude(claude_dir: &Path, since: u64, under: Option<&Path>) -> Vec<FileRead> {
    let from = UNIX_EPOCH
        .checked_add(Duration::from_secs(since))
        .unwrap_or(SystemTime::now());
    let mut calls: HashMap<String, FileRead> = HashMap::new();
    let found = crate::context_usage::each_transcript(claude_dir, from, read_calls);
    for (id, read) in found.into_iter().flatten() {
        // The threads finish in any order; the copy that wins must not change.
        let kept = calls.entry(id).or_insert_with(|| read.clone());
        if (read.ts, &read.ctx) < (kept.ts, &kept.ctx) {
            *kept = read;
        }
    }
    calls
        .into_values()
        .filter(|r| r.ts >= since && under.is_none_or(|d| Path::new(&r.file).starts_with(d)))
        .collect()
}

fn read_calls(transcript: &Path) -> Vec<(String, FileRead)> {
    let mut out = Vec::new();
    let Ok(file) = std::fs::File::open(transcript) else {
        return out;
    };
    let wanted = regex::bytes::Regex::new(r#""name":"Read""#).expect("valid pattern");
    let ctx = context_of(transcript);
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let mut line = Vec::new();
    while matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
        if wanted.is_match(&line) {
            if let Ok(entry) = serde_json::from_slice::<serde_json::Value>(&line) {
                collect(&entry, ctx.as_deref(), &mut out);
            }
        }
        line.clear();
    }
    out
}

fn collect(entry: &serde_json::Value, ctx: Option<&str>, out: &mut Vec<(String, FileRead)>) {
    // Without a date it is a stored copy of an API request, not the call.
    let stamp = entry["timestamp"].as_str();
    let Some(ts) = stamp.and_then(crate::context_usage::epoch) else {
        return;
    };
    let ts = ts.max(0) as u64;
    let blocks = entry["message"]["content"].as_array();
    for block in blocks.into_iter().flatten() {
        if block["type"] != "tool_use" || block["name"] != "Read" {
            continue;
        }
        if let (Some(id), Some(file)) = (block["id"].as_str(), block["input"]["file_path"].as_str())
        {
            let read = FileRead {
                ts,
                file: file.to_string(),
                ctx: ctx.map(String::from),
                by_tool: true,
            };
            out.push((id.to_string(), read));
        }
    }
}

/// The hook's key for the same conversation: `<session>`, or
/// `<session>.<id>` for `<session>/subagents/agent-<id>.jsonl`.
fn context_of(transcript: &Path) -> Option<String> {
    let stem = transcript.file_stem()?.to_str()?;
    let Some(agent) = stem.strip_prefix("agent-") else {
        return Some(stem.to_string());
    };
    let session = transcript.parent()?.parent()?.file_name()?.to_str()?;
    Some(format!("{session}.{agent}"))
}

#[cfg(test)]
#[path = "file_reads_tests.rs"]
mod tests;
