//! Which files agents open and how often: the hook's log of shell reads plus,
//! for Claude Code, the Read tool calls in its transcripts.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use regex::bytes::Regex;
use serde::{Deserialize, Serialize};

use crate::read_log::ReadEntry;

/// One file opened once.
#[derive(Debug)]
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

#[derive(Debug, Serialize)]
pub(crate) struct Totals {
    pub reads: usize,
    pub files: usize,
    pub again: usize,
}

/// Per file, most read first.
pub(crate) fn per_file<'a>(reads: impl IntoIterator<Item = &'a FileRead>) -> Vec<(String, Count)> {
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    let mut files: HashMap<&str, Count> = HashMap::new();
    for r in reads {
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

pub(crate) fn from_shell(noted: &[ReadEntry]) -> Vec<FileRead> {
    let one = |e: &ReadEntry, file: &String| FileRead {
        ts: e.ts,
        file: file.clone(),
        ctx: e.ctx.clone(),
        by_tool: false,
    };
    noted
        .iter()
        .flat_map(|e| e.files.iter().map(move |f| one(e, f)))
        .collect()
}

/// The Read tool calls of Claude Code. A resumed session copies its history,
/// ids included, so each id counts once.
pub(crate) fn from_claude(claude_dir: &Path, since: u64, under: Option<&Path>) -> Vec<FileRead> {
    let wanted = Regex::new(r#""name":"Read""#).expect("valid pattern");
    let changed = UNIX_EPOCH + Duration::from_secs(since);
    let mut calls: Vec<(String, FileRead)> =
        crate::context_usage::each_transcript(claude_dir, changed, |path| {
            read_calls(path, &wanted, since)
        })
        .into_iter()
        .flatten()
        .collect();
    // The kept copy must not depend on which thread finished first.
    calls.sort_by(|(a, x), (b, y)| (a, x.ts, &x.ctx).cmp(&(b, y.ts, &y.ctx)));
    calls.dedup_by(|b, a| a.0 == b.0);
    calls
        .into_iter()
        .map(|(_, read)| read)
        .filter(|r| under.is_none_or(|d| Path::new(&r.file).starts_with(d)))
        .collect()
}

/// Read first, alone: skipping the rest of a long line costs little.
#[derive(Deserialize)]
struct Stamp {
    timestamp: Option<String>,
}

fn read_calls(transcript: &Path, wanted: &Regex, since: u64) -> Vec<(String, FileRead)> {
    let mut out = Vec::new();
    let Ok(file) = std::fs::File::open(transcript) else {
        return out;
    };
    let ctx = context_of(transcript);
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let mut line = Vec::new();
    while matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
        if wanted.is_match(&line) {
            // Without a date it is a stored copy of an API request, not the call.
            let stamp = serde_json::from_slice::<Stamp>(&line).ok();
            let ts = stamp
                .and_then(|s| crate::context_usage::epoch(&s.timestamp?))
                .map_or(0, |t| t.max(0) as u64);
            if ts > 0 && ts >= since {
                collect(&line, ts, ctx.as_deref(), &mut out);
            }
        }
        line.clear();
    }
    out
}

fn collect(line: &[u8], ts: u64, ctx: Option<&str>, out: &mut Vec<(String, FileRead)>) {
    let Ok(entry) = serde_json::from_slice::<serde_json::Value>(line) else {
        return;
    };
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
