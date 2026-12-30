//! What Claude Code sessions really used, over every transcript of the last
//! days: MCP calls, skills, and the cost of resuming after a long pause.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::Deserialize;

use crate::context_load::server_of;

const THREADS: usize = 4;
/// Claude Code's cache entry lives one hour; after it the whole context is written again.
const PAUSE_SECS: i64 = 3600;
const REBUILD_TOKENS: u64 = 20_000;

#[derive(Debug, Default)]
pub(crate) struct Usage {
    pub sessions: usize,
    pub mcp_calls: HashMap<String, usize>,
    pub skills: HashSet<String>,
    pub resumes: usize,
    /// Share of the total cost, 0 to 1.
    pub resume_share: f64,
}

/// A resumed or forked session copies its history, ids included, so all is keyed by id.
#[derive(Default)]
struct Found {
    /// Request id: its cost, and whether it paid for a long pause.
    requests: HashMap<String, (f64, bool)>,
    /// Call id: MCP server or skill.
    calls: HashMap<String, Call>,
}

enum Call {
    Mcp(String),
    Skill(String),
}

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    timestamp: String,
    subtype: Option<String>,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Tokens>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Tokens {
    input_tokens: u64,
    cache_read_input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_creation: Option<Writes>,
    output_tokens: u64,
}

#[derive(Deserialize)]
struct Writes {
    #[serde(default)]
    ephemeral_5m_input_tokens: u64,
}

impl Tokens {
    /// In units of one uncached input token (docs/development/context-cost-research.md).
    fn cost(&self) -> f64 {
        let short = self
            .cache_creation
            .as_ref()
            .map_or(0, |w| w.ephemeral_5m_input_tokens)
            .min(self.cache_creation_input_tokens);
        let long = self.cache_creation_input_tokens - short;
        self.input_tokens as f64
            + self.cache_read_input_tokens as f64 * 0.05
            + short as f64 * 1.25
            + long as f64 * 2.0
            + self.output_tokens as f64 * 5.0
    }
}

/// `read` of every transcript changed since then, on a few threads.
pub(crate) fn each_transcript<T: Send>(
    claude_dir: &Path,
    since: SystemTime,
    read: impl Fn(&Path) -> T + Sync,
) -> Vec<T> {
    let mut files = Vec::new();
    transcripts(&claude_dir.join("projects"), since, &mut files);
    // Biggest first, so no thread is left alone with a huge file at the end.
    files.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    let (next, all) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..THREADS.min(files.len()) {
            s.spawn(|| {
                while let Some((path, _)) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = read(path);
                    all.lock().unwrap_or_else(|e| e.into_inner()).push(found);
                }
            });
        }
    });
    all.into_inner().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn scan(claude_dir: &Path, since: SystemTime) -> Usage {
    let cut = since
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let all = each_transcript(claude_dir, since, |path| read(path, cut));
    let sessions = all.len();
    let mut found = Found::default();
    for one in all {
        found.calls.extend(one.calls);
        for (id, (cost, pause)) in one.requests {
            let r = found.requests.entry(id).or_insert((0.0, false));
            *r = (r.0.max(cost), r.1 || pause);
        }
    }
    let mut usage = Usage {
        sessions,
        ..Usage::default()
    };
    for call in found.calls.into_values() {
        match call {
            Call::Mcp(server) => *usage.mcp_calls.entry(server).or_default() += 1,
            Call::Skill(name) => {
                usage.skills.insert(name);
            }
        }
    }
    let total: f64 = found.requests.values().map(|r| r.0).sum();
    let paused: Vec<f64> = found
        .requests
        .values()
        .filter(|r| r.1)
        .map(|r| r.0)
        .collect();
    usage.resumes = paused.len();
    if total > 0.0 {
        usage.resume_share = paused.iter().sum::<f64>() / total;
    }
    usage
}

fn transcripts(dir: &Path, since: SystemTime, out: &mut Vec<(PathBuf, u64)>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, Ok(kind)) = (entry.path(), entry.file_type()) else {
            continue;
        };
        if kind.is_dir() {
            transcripts(&path, since, out);
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            if let Ok(meta) = entry.metadata() {
                if meta.modified().is_ok_and(|m| m >= since) {
                    out.push((path, meta.len()));
                }
            }
        }
    }
}

fn read(path: &Path, cut: i64) -> Found {
    let mut found = Found::default();
    let Ok(file) = std::fs::File::open(path) else {
        return found;
    };
    // A quote inside a JSON string is escaped, so these only match real keys.
    let wanted = regex::bytes::Regex::new(
        r#""usage":\{|"name":"(?:mcp__|Skill")|"subtype":"compact_boundary""#,
    )
    .expect("valid pattern");
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let mut line = Vec::new();
    // Time and model of the previous request; none after a compaction.
    let mut last: Option<(i64, Option<String>)> = None;
    let mut seen = HashSet::new();
    loop {
        line.clear();
        if !matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
            return found;
        }
        if !wanted.is_match(&line) {
            continue;
        }
        let Ok(entry) = serde_json::from_slice::<Line>(&line) else {
            continue;
        };
        if entry.subtype.as_deref() == Some("compact_boundary") {
            last = None;
            continue;
        }
        let (Some(at), Some(msg)) = (epoch(&entry.timestamp), entry.message) else {
            continue;
        };
        if at >= cut {
            calls(&line, &mut found.calls);
        }
        let (Some(id), Some(tokens)) = (msg.id, msg.usage) else {
            continue;
        };
        if !seen.insert(id.clone()) {
            // One line per content block: only the last has the whole output.
            if let Some(known) = found.requests.get_mut(&id) {
                known.0 = known.0.max(tokens.cost());
            }
            continue;
        }
        let written = tokens.cache_creation_input_tokens;
        let paused = written > REBUILD_TOKENS
            && written > tokens.cache_read_input_tokens
            && last
                .as_ref()
                .is_some_and(|(t, model)| at - t > PAUSE_SECS && *model == msg.model);
        if at >= cut {
            found.requests.insert(id, (tokens.cost(), paused));
        }
        last = Some((at, msg.model));
    }
}

fn calls(line: &[u8], out: &mut HashMap<String, Call>) {
    let Ok(entry) = serde_json::from_slice::<serde_json::Value>(line) else {
        return;
    };
    let blocks = entry["message"]["content"].as_array();
    for block in blocks.into_iter().flatten() {
        let (Some("tool_use"), Some(id), Some(name)) = (
            block["type"].as_str(),
            block["id"].as_str(),
            block["name"].as_str(),
        ) else {
            continue;
        };
        let call = match (server_of(name), block["input"]["skill"].as_str()) {
            (Some(server), _) => Call::Mcp(server.to_string()),
            (None, Some(skill)) if name == "Skill" => Call::Skill(skill.to_string()),
            _ => continue,
        };
        out.insert(id.to_string(), call);
    }
}

/// Seconds since 1970 of `2026-12-30T10:20:30.123Z`, the only form Claude Code writes.
pub(crate) fn epoch(stamp: &str) -> Option<i64> {
    let n = |range: std::ops::Range<usize>| stamp.get(range)?.parse::<u8>().ok();
    let month = time::Month::try_from(n(5..7)?).ok()?;
    let date = time::Date::from_calendar_date(stamp.get(..4)?.parse().ok()?, month, n(8..10)?);
    let clock = time::Time::from_hms(n(11..13)?, n(14..16)?, n(17..19)?);
    Some(
        time::PrimitiveDateTime::new(date.ok()?, clock.ok()?)
            .assume_utc()
            .unix_timestamp(),
    )
}

#[cfg(test)]
#[path = "context_usage_tests.rs"]
mod tests;
