//! The hook notes the files a shell command reads; `trs stats` shows them.
#![cfg(unix)]

use crate::support;

use assert_cmd::Command;
use serde_json::json;
use std::path::Path;

/// `home` is both the project and `~`; trs keeps its data in `home/.trs`.
fn hook(home: &Path, caller: &str, cmd: &str) -> Option<serde_json::Value> {
    let input = json!({
        "hook_event_name": "PreToolUse", "tool_name": "Bash", "session_id": "s1",
        "tool_input": { "command": cmd }, "cwd": home,
    });
    let data = home.join(".trs");
    let env = [("TRS_HOME", data.as_path())];
    support::run_hook(caller, &input, home, &env, &["CLAUDE_CONFIG_DIR"], None)
}

fn stats(home: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("trs")
        .unwrap()
        .arg("stats")
        .args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("TRS_HOME", home.join(".trs"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn json_of(home: &Path, args: &[&str]) -> serde_json::Value {
    serde_json::from_str(&stats(home, args)).unwrap()
}

fn home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("a.txt"), "x\n").unwrap();
    std::fs::write(home.path().join("b.txt"), "x\n").unwrap();
    home
}

#[test]
fn a_read_runs_as_written_and_is_counted() {
    let home = home();
    assert!(hook(home.path(), "claude", "cat a.txt").is_none());
    assert!(hook(home.path(), "claude", "sed -n 1p a.txt | wc -l").is_none());
    assert!(hook(home.path(), "claude", "git status && cat b.txt").is_some());

    let doc = json_of(home.path(), &["--reads", "--json"]);
    assert_eq!(doc["shell"], json!({"reads": 3, "files": 2, "again": 1}));
    let top = &doc["by_file"][0];
    assert!(top["file"].as_str().unwrap().ends_with("a.txt"), "{doc}");
    assert_eq!((&top["reads"], &top["again"]), (&json!(2), &json!(1)));
}

#[test]
fn reads_join_the_category_view_with_their_agent() {
    let home = home();
    hook(home.path(), "claude", "cat a.txt");
    hook(home.path(), "codex", "cat a.txt; cat b.txt");
    let doc = json_of(home.path(), &["--by-category", "--by-agent", "--json"]);
    let count = |agent: &str| {
        let rows = doc["by_agent_category"].as_array().unwrap();
        let row = rows.iter().find(|r| r["agent"] == agent).unwrap();
        assert_eq!(row["category"], "read");
        row["count"].as_u64().unwrap()
    };
    assert_eq!((count("claude"), count("codex")), (1, 2), "{doc}");
}

#[test]
fn the_claude_read_tool_is_added_from_its_transcripts() {
    let home = home();
    let dir = home.path().join(".claude/projects/p");
    std::fs::create_dir_all(&dir).unwrap();
    let line = json!({
        "timestamp": "2099-01-01T00:00:00Z",
        "message": { "content": [{ "type": "tool_use", "id": "t1", "name": "Read",
                                   "input": { "file_path": home.path().join("a.txt") } }] },
    });
    std::fs::write(dir.join("s1.jsonl"), line.to_string() + "\n").unwrap();
    hook(home.path(), "claude", "cat a.txt");
    let doc = json_of(home.path(), &["--reads", "--json"]);
    assert_eq!(doc["read_tool"]["reads"], 1, "{doc}");
    let top = &doc["by_file"][0];
    assert_eq!(
        (&top["reads"], &top["again"], &top["sessions"]),
        (&json!(2), &json!(1), &json!(1))
    );
}

#[test]
fn a_read_trs_did_not_touch_leaves_the_savings() {
    let home = home();
    let data = home.path().join(".trs");
    std::fs::create_dir_all(&data).unwrap();
    let entry = |cmd: &str, out: usize| {
        json!({"ts": 1_790_000_000, "cmd": cmd, "in_bytes": 1000, "out_bytes": out,
               "saved_pct": 0, "ms": 1, "cwd": "/x"})
        .to_string()
    };
    let lines = [
        entry("cat a.txt", 1000),
        entry("cat a.txt", 400),
        entry("git status", 200),
    ];
    std::fs::write(data.join("history.jsonl"), lines.join("\n") + "\n").unwrap();
    let doc = json_of(home.path(), &["--json"]);
    // The compressed read stays: an older version really cut it.
    assert_eq!(doc["total_commands"], 2, "{doc}");
    assert_eq!(doc["avg_reduction_pct"], 70.0, "{doc}");
    assert!(stats(home.path(), &[]).contains("1 runs left out"));

    hook(home.path(), "claude", "cat a.txt");
    assert!(stats(home.path(), &[]).contains("reads: 1 · files: 1"));
}

#[test]
fn no_reads_says_so() {
    let home = home();
    assert!(stats(home.path(), &["--reads"]).contains("No file reads"));
}
