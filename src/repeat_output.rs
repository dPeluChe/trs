//! A command that prints exactly what it printed earlier in the same agent
//! context gets one line instead of the same bytes again: the earlier copy is
//! still in the conversation, and every later turn re-reads it. Claude Code
//! only, where the hook knows the session, the subagent, and compactions.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Set by the hook on the command it rewrites: `<session>` or `<session>.<agent>`.
pub(crate) const CTX_ENV: &str = "TRS_CTX";
/// Below this the marker saves too little to be worth a line the agent must parse.
const MIN_BYTES: usize = 512;
const KEEP_SECS: u64 = 2 * 24 * 60 * 60;
const COMPACTED: &[u8] = b"\"subtype\":\"compact_boundary\"";

fn valid_id(s: &str) -> bool {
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

/// The agent context a hook envelope belongs to; a subagent never saw its
/// parent's outputs, so it gets its own.
pub(crate) fn context_key(json: &serde_json::Value) -> Option<String> {
    let session = json["session_id"].as_str().filter(|s| valid_id(s))?;
    Some(match json["agent_id"].as_str().filter(|s| valid_id(s)) {
        Some(agent) => format!("{session}.{agent}"),
        None => session.to_string(),
    })
}

fn seen_dir() -> Option<PathBuf> {
    crate::tracker::trs_dir().map(|d| d.join("seen"))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Hook side: a compaction since the last call drops what a context saw, so
/// its records go. Reads only the transcript bytes added since then; a
/// subagent's own transcript sits at `<session>/subagents/agent-<id>.jsonl`.
pub(crate) fn sync_compaction(json: &serde_json::Value) {
    let (Some(session), Some(transcript), Some(dir)) = (
        json["session_id"].as_str().filter(|s| valid_id(s)),
        json["transcript_path"].as_str().map(Path::new),
        seen_dir(),
    ) else {
        return;
    };
    sync_in(&dir, session, transcript);
    if let Some(agent) = json["agent_id"].as_str().filter(|s| valid_id(s)) {
        let own = transcript.with_extension("").join("subagents");
        let own = own.join(format!("agent-{agent}.jsonl"));
        sync_in(&dir, &format!("{session}.{agent}"), &own);
    }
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
    if let Some(from) = from.filter(|&f| f < len) {
        let mut added = Vec::new();
        let read = file
            .seek(SeekFrom::Start(from))
            .and_then(|_| file.take(len - from).read_to_end(&mut added));
        if read.is_ok() && added.windows(COMPACTED.len()).any(|w| w == COMPACTED) {
            forget(dir, key);
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&mark, len.to_string());
}

fn forget(dir: &Path, key: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let records = name == key || name.starts_with(&format!("{key}."));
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

/// Run side: when this exact output was already shown in this agent context,
/// the unix time it was first shown. Otherwise records it and returns None.
pub(crate) fn earlier_copy(fcmd: &str, stdout: &str, stderr: &str, code: i32) -> Option<u64> {
    let key = std::env::var(CTX_ENV).ok().filter(|k| valid_key(k))?;
    if stdout.len() + stderr.len() < MIN_BYTES {
        return None;
    }
    let cwd = std::env::current_dir().map(|d| d.to_string_lossy().into_owned());
    let cwd = cwd.unwrap_or_default();
    let print = fingerprint(&[&cwd, fcmd, &code.to_string(), stdout, stderr]);
    check_in(&seen_dir()?, &key, &print, now())
}

fn check_in(dir: &Path, key: &str, print: &str, at: u64) -> Option<u64> {
    let path = dir.join(key);
    let records = std::fs::read_to_string(&path).unwrap_or_default();
    let first = records.lines().find_map(|l| {
        let (p, t) = l.split_once(' ')?;
        (p == print).then(|| t.parse().ok()).flatten()
    });
    if first.is_some() {
        return first;
    }
    if records.is_empty() {
        let _ = std::fs::create_dir_all(dir);
        prune(dir, at);
    }
    // O_APPEND keeps parallel tool calls in one session from tearing lines.
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path);
    if let Ok(mut f) = file {
        let _ = f.write_all(format!("{print} {at}\n").as_bytes());
    }
    None
}

fn prune(dir: &Path, at: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let modified = e.metadata().and_then(|m| m.modified()).ok();
        let age = modified
            .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| at.saturating_sub(d.as_secs()));
        if age > KEEP_SECS {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The line printed in place of the repeated output.
pub(crate) fn marker(first_at: u64, full_text: Option<&str>) -> String {
    let ago = now().saturating_sub(first_at);
    let when = match ago {
        0..=59 => format!("{ago}s ago"),
        60..=3599 => format!("{} min ago", ago / 60),
        _ => format!("{} h ago", ago / 3600),
    };
    let rest = full_text.map_or(String::new(), |p| format!("; full text: {p}"));
    format!("[trs] unchanged: same output as {when}, still earlier in this conversation{rest}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("trs-repeat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_second_identical_output_is_found_and_a_changed_one_is_not() {
        let dir = tmp("seen");
        let a = fingerprint(&["/r", "cat x", "0", "body", ""]);
        let b = fingerprint(&["/r", "cat x", "0", "body changed", ""]);
        assert_eq!(check_in(&dir, "s1", &a, 100), None);
        assert_eq!(check_in(&dir, "s1", &a, 200), Some(100));
        assert_eq!(check_in(&dir, "s1", &b, 300), None);
        // Another context never saw it.
        assert_eq!(check_in(&dir, "s1.agent7", &a, 400), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exit_code_and_directory_are_part_of_the_output() {
        let ok = fingerprint(&["/r", "cargo test", "0", "x", ""]);
        assert_ne!(ok, fingerprint(&["/r", "cargo test", "1", "x", ""]));
        assert_ne!(ok, fingerprint(&["/other", "cargo test", "0", "x", ""]));
    }

    #[test]
    fn a_compaction_forgets_the_session_and_its_subagents_only() {
        let dir = tmp("compact");
        let transcript = dir.join("t.jsonl");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&transcript, "{\"type\":\"user\"}\n").unwrap();
        sync_in(&dir, "s1", &transcript);
        let p = fingerprint(&["x"]);
        check_in(&dir, "s1", &p, 1);
        check_in(&dir, "s1.agent7", &p, 1);
        check_in(&dir, "s2", &p, 1);
        let mut t = std::fs::OpenOptions::new()
            .append(true)
            .open(&transcript)
            .unwrap();
        writeln!(
            t,
            "{{\"type\":\"system\",\"subtype\":\"compact_boundary\"}}"
        )
        .unwrap();
        sync_in(&dir, "s1", &transcript);
        assert_eq!(check_in(&dir, "s1", &p, 2), None);
        assert_eq!(check_in(&dir, "s1.agent7", &p, 2), None);
        assert_eq!(check_in(&dir, "s2", &p, 2), Some(1));
        // The boundary is only read once.
        sync_in(&dir, "s1", &transcript);
        assert_eq!(check_in(&dir, "s1", &p, 3), Some(2));
        // A subagent's own compaction forgets only that subagent.
        let own = dir.join("own.jsonl");
        std::fs::write(&own, "{}\n").unwrap();
        sync_in(&dir, "s1.agent7", &own);
        check_in(&dir, "s1.agent7", &p, 4);
        std::fs::write(&own, "{}\n{\"subtype\":\"compact_boundary\"}\n").unwrap();
        sync_in(&dir, "s1.agent7", &own);
        assert_eq!(check_in(&dir, "s1.agent7", &p, 5), None);
        assert_eq!(check_in(&dir, "s1", &p, 5), Some(2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keys_come_from_the_envelope_and_reject_anything_path_like() {
        let j = serde_json::json!({"session_id": "abc-1", "agent_id": "a7"});
        assert_eq!(context_key(&j).as_deref(), Some("abc-1.a7"));
        let j = serde_json::json!({"session_id": "abc-1"});
        assert_eq!(context_key(&j).as_deref(), Some("abc-1"));
        let j = serde_json::json!({"session_id": "../etc"});
        assert_eq!(context_key(&j), None);
        assert!(valid_key("abc-1.a7"));
        assert!(!valid_key("a.b.c"));
        assert!(!valid_key("a/b"));
        assert!(!valid_key(""));
    }
}
