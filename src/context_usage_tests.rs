use super::*;
use serde_json::{json, Value};

const DAY: &str = "2026-12-30";

fn request(id: &str, clock: &str, read: u64, write: u64, output: u64) -> Value {
    json!({"timestamp": format!("{DAY}T{clock}.000Z"), "message": {
        "id": id, "model": "m", "role": "assistant", "content": [],
        "usage": {"input_tokens": 0, "cache_read_input_tokens": read,
                  "cache_creation_input_tokens": write, "output_tokens": output}}})
}

fn call(id: &str, name: &str, input: Value) -> Value {
    json!({"timestamp": format!("{DAY}T10:00:00.000Z"), "message": {"role": "assistant",
        "content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}})
}

fn usage(files: &[(&str, Vec<Value>)]) -> Usage {
    usage_since(files, SystemTime::UNIX_EPOCH)
}

fn usage_since(files: &[(&str, Vec<Value>)], since: SystemTime) -> Usage {
    let home = tempfile::tempdir().unwrap();
    for (name, entries) in files {
        let path = home.path().join("projects").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = entries.iter().map(|e| format!("{e}\n")).collect();
        std::fs::write(path, text).unwrap();
    }
    scan(home.path(), since)
}

#[test]
fn calls_count_once_when_a_session_copies_its_history() {
    let history = vec![
        call("1", "mcp__db__query", json!({})),
        call("2", "Skill", json!({"skill": "review"})),
        call("3", "Bash", json!({"command": "echo mcp__db__query"})),
    ];
    let resumed = [history.clone(), history.clone()].concat();
    let u = usage(&[("p/a.jsonl", resumed), ("p/s/subagents/b.jsonl", history)]);
    assert_eq!(u.sessions, 2);
    assert_eq!(u.mcp_calls, HashMap::from([("db".to_string(), 1)]));
    assert_eq!(u.skills, HashSet::from(["review".to_string()]));
}

#[test]
fn a_rebuild_after_an_hour_is_a_long_pause() {
    let u = usage(&[(
        "p/a.jsonl",
        vec![
            request("1", "08:00:00", 0, 50_000, 0),
            request("2", "08:30:00", 50_000, 1_000, 0),
            request("3", "10:00:00", 0, 50_000, 0),
        ],
    )]);
    assert_eq!(u.resumes, 1);
    let total = 100_000.0 + 2_500.0 + 2_000.0 + 100_000.0;
    assert!((u.resume_share - 100_000.0 / total).abs() < 1e-9);
}

#[test]
fn a_compaction_or_a_new_model_is_not_a_pause() {
    let mut other_model = request("3", "13:00:00", 0, 50_000, 0);
    other_model["message"]["model"] = json!("n");
    let u = usage(&[(
        "p/a.jsonl",
        vec![
            request("1", "08:00:00", 0, 50_000, 0),
            json!({"subtype": "compact_boundary", "timestamp": format!("{DAY}T10:00:00Z")}),
            request("2", "10:00:00", 0, 50_000, 0),
            other_model,
        ],
    )]);
    assert_eq!(u.resumes, 0);
}

#[test]
fn copied_history_does_not_turn_the_clock_back() {
    let old = request("1", "08:00:00", 0, 50_000, 0);
    let entries = vec![
        old.clone(),
        request("2", "11:59:00", 50_000, 100, 0),
        old,
        request("3", "12:00:00", 0, 50_000, 0),
    ];
    assert_eq!(usage(&[("p/a.jsonl", entries.clone())]).resumes, 0);
    // The first request is older than the window here, the copy too.
    let nine = epoch(&format!("{DAY}T09:00:00Z")).unwrap() as u64;
    let since = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(nine);
    let u = usage_since(&[("p/a.jsonl", entries)], since);
    assert_eq!((u.sessions, u.resumes), (1, 0));
}

#[test]
fn a_reply_costs_what_its_last_line_says() {
    let u = usage(&[(
        "p/a.jsonl",
        vec![
            request("1", "08:00:00", 0, 50_000, 1),
            request("1", "08:00:01", 0, 50_000, 20_000),
            request("2", "10:00:00", 0, 50_000, 0),
        ],
    )]);
    assert!((u.resume_share - 100_000.0 / 300_000.0).abs() < 1e-9);
}

#[test]
fn a_stamp_is_read_as_utc() {
    assert_eq!(epoch("1970-01-02T00:00:01.500Z"), Some(86_401));
    assert_eq!(epoch(""), None);
    assert_eq!(epoch("yesterday, about noon"), None);
}
