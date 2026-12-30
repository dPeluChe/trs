//! An output identical to one already shown in the same agent context prints
//! one line instead: the earlier copy is still in the conversation and every
//! later turn re-reads it. Only for a hook that names the session.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Set by the hook on the command it rewrites: `<session>` or `<session>.<agent>`.
pub(crate) const CTX_ENV: &str = "TRS_CTX";
/// Below this the marker saves too little to be worth a line the agent must parse.
const MIN_BYTES: usize = 512;
const KEEP_SECS: u64 = 2 * 24 * 60 * 60;
const COMPACTED: &[u8] = b"\"subtype\":\"compact_boundary\"";

/// Also the label rule for `TRS_AGENT=` in the rewrite guard.
pub(crate) fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Also what the rewrite guard accepts after `TRS_CTX=`.
pub(crate) fn valid_key(k: &str) -> bool {
    let mut parts = k.split('.');
    let ok = parts.next().is_some_and(valid_id) && parts.next().is_none_or(valid_id);
    ok && parts.next().is_none()
}

fn seen_dir() -> Option<PathBuf> {
    crate::tracker::trs_dir().map(|d| d.join("seen"))
}

/// Which conversation a hook call belongs to: `<session>` or `<session>.<agent>`.
pub(crate) fn context_key(json: &serde_json::Value) -> Option<String> {
    let session = json["session_id"].as_str().filter(|s| valid_id(s))?;
    let agent = json["agent_id"].as_str().filter(|s| valid_id(s));
    Some(agent.map_or(session.to_string(), |a| format!("{session}.{a}")))
}

/// Hook side: the context key for this envelope (a subagent never saw its
/// parent's outputs), after dropping what a compaction since the last call
/// erased. A subagent's own transcript is `<session>/subagents/agent-<id>.jsonl`.
pub(crate) fn enter_context(json: &serde_json::Value) -> Option<String> {
    let key = context_key(json)?;
    let (session, agent) = match key.split_once('.') {
        Some((session, agent)) => (session, Some(agent)),
        None => (key.as_str(), None),
    };
    if let (Some(transcript), Some(dir)) = (json["transcript_path"].as_str(), seen_dir()) {
        let transcript = Path::new(transcript);
        sync_in(&dir, session, transcript);
        if let Some(agent) = agent {
            let own = transcript.with_extension("").join("subagents");
            sync_in(&dir, &key, &own.join(format!("agent-{agent}.jsonl")));
        }
    }
    Some(key)
}

/// `key` is a session (its subagents go with it) or `session.agent`.
fn sync_in(dir: &Path, key: &str, transcript: &Path) {
    let Ok(mut file) = std::fs::File::open(transcript) else {
        return;
    };
    let len = file.metadata().map_or(0, |m| m.len());
    let mark = dir.join(format!("{key}.offset"));
    let from = std::fs::read_to_string(&mark)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok());
    if from == Some(len) {
        return;
    }
    if let Some(from) = from.filter(|&f| f < len) {
        let at = file.seek(SeekFrom::Start(from));
        if at.is_ok() && contains(file.take(len - from), COMPACTED) {
            forget(dir, key);
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = crate::fs_atomic::write_atomic(&mark, &len.to_string());
}

/// Fixed-size chunks; the tail kept between them finds a match split across two.
fn contains(mut r: impl Read, needle: &[u8]) -> bool {
    let mut buf = vec![0u8; 64 * 1024];
    let mut kept = 0;
    loop {
        let end = match r.read(&mut buf[kept..]) {
            Ok(0) | Err(_) => return false,
            Ok(n) => kept + n,
        };
        if buf[..end].windows(needle.len()).any(|w| w == needle) {
            return true;
        }
        kept = (needle.len() - 1).min(end);
        buf.copy_within(end - kept..end, 0);
    }
}

fn forget(dir: &Path, key: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let nested = format!("{key}.");
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let records = name == key || name.starts_with(&nested);
        if records && !name.ends_with(".offset") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Two seeded passes: a collision here would claim a changed output is unchanged.
fn fingerprint(parts: &[&str]) -> String {
    let pass = |seed: u8| {
        let mut h = DefaultHasher::new();
        seed.hash(&mut h);
        parts.hash(&mut h);
        h.finish()
    };
    format!("{:016x}{:016x}", pass(1), pass(2))
}

/// An output already shown in this context.
pub(crate) struct Earlier {
    pub(crate) at: u64,
    path: Option<String>,
    records: PathBuf,
    print: String,
}

impl Earlier {
    /// The saved full text: the one an earlier repeat saved while it still
    /// exists, else `save()`'s, remembered for the next repeat.
    pub(crate) fn full_text(&self, save: impl FnOnce() -> Option<String>) -> Option<String> {
        if let Some(p) = self.path.as_ref().filter(|p| Path::new(p).exists()) {
            return Some(p.clone());
        }
        let path = save()?;
        append(
            &self.records,
            &format!("{} {} {path}\n", self.print, self.at),
        );
        Some(path)
    }
}

/// Run side: this exact output as already shown in this agent context, or
/// None after recording it.
pub(crate) fn earlier_copy(fcmd: &str, stdout: &str, stderr: &str, code: i32) -> Option<Earlier> {
    let key = std::env::var(CTX_ENV).ok().filter(|k| valid_key(k))?;
    if stdout.len() + stderr.len() < MIN_BYTES {
        return None;
    }
    let cwd = std::env::current_dir().map(|d| d.to_string_lossy().into_owned());
    let cwd = cwd.unwrap_or_default();
    let print = fingerprint(&[&cwd, fcmd, &code.to_string(), stdout, stderr]);
    check_in(&seen_dir()?, &key, print, crate::update_check::now())
}

fn check_in(dir: &Path, key: &str, print: String, at: u64) -> Option<Earlier> {
    let records = dir.join(key);
    let lines = std::fs::read_to_string(&records).unwrap_or_default();
    let mut found: Option<(u64, Option<String>)> = None;
    for l in lines.lines() {
        let mut f = l.splitn(3, ' ');
        if f.next() != Some(print.as_str()) {
            continue;
        }
        let Some(t) = f.next().and_then(|t| t.parse().ok()) else {
            continue;
        };
        let path = f.next().map(str::to_string);
        found = Some(match found {
            Some((first, old)) => (first, path.or(old)),
            None => (t, path),
        });
    }
    if let Some((at, path)) = found {
        return Some(Earlier {
            at,
            path,
            records,
            print,
        });
    }
    if lines.is_empty() {
        let _ = std::fs::create_dir_all(dir);
        prune(dir, at);
    }
    append(&records, &format!("{print} {at}\n"));
    None
}

/// O_APPEND keeps parallel tool calls in one session from tearing lines.
fn append(path: &Path, line: &str) {
    if let Ok(mut f) = crate::tracker::open_user_only(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn prune(dir: &Path, at: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let modified = e.metadata().and_then(|m| m.modified()).ok();
        let age = modified
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| at.saturating_sub(d.as_secs()));
        if age > KEEP_SECS {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The line printed in place of the repeated output.
pub(crate) fn marker(first_at: u64, full_text: Option<&str>) -> String {
    let ago = crate::update_check::now().saturating_sub(first_at);
    let when = match ago {
        0..=59 => format!("{ago}s ago"),
        60..=3599 => format!("{} min ago", ago / 60),
        _ => format!("{} h ago", ago / 3600),
    };
    let rest = full_text.map_or(String::new(), |p| format!("; full text: {p}"));
    format!("[trs] unchanged: same output as {when}, still earlier in this conversation{rest}\n")
}

#[cfg(test)]
#[path = "repeat_output_tests.rs"]
mod tests;
