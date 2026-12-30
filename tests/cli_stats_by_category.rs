//! `trs stats --by-category` over a history written by the test.

use assert_cmd::Command;

const HISTORY: &[(&str, Option<&str>)] = &[
    ("cat a.rs", Some("claude")),
    ("sed -n 1,9p a.rs", Some("claude")),
    ("timeout 60 cargo test", Some("claude")),
    ("git status", Some("codex")),
    ("git log", Some("codex")),
    ("frobnicate", None),
];

fn stats(home: &std::path::Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("trs")
        .unwrap()
        .arg("stats")
        .args(args)
        .env("TRS_HOME", home)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn home_with_history() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let lines: Vec<String> = HISTORY
        .iter()
        .enumerate()
        .map(|(i, (cmd, agent))| {
            serde_json::json!({
                "ts": 1_790_000_000 + i, "cmd": cmd, "in_bytes": 1000, "out_bytes": 400,
                "saved_pct": 60, "ms": 5, "cwd": "/x", "agent": agent,
            })
            .to_string()
        })
        .collect();
    std::fs::write(home.path().join("history.jsonl"), lines.join("\n") + "\n").unwrap();
    home
}

fn json(home: &std::path::Path, args: &[&str]) -> serde_json::Value {
    serde_json::from_str(&stats(home, args)).unwrap()
}

#[test]
fn lists_every_category_used_with_its_share() {
    let home = home_with_history();
    let text = stats(home.path(), &["--by-category"]);
    for row in ["read", "git", "build", "other"] {
        assert!(text.contains(row), "lost {row}: {text}");
    }
    assert!(text.contains("33.3%"), "{text}");
    assert!(text.contains("lower bounds"), "{text}");
}

#[test]
fn json_rows_are_most_used_first() {
    let home = home_with_history();
    let doc = json(home.path(), &["--by-category", "--json"]);
    let rows = doc["by_category"].as_array().unwrap();
    let counts: Vec<u64> = rows.iter().map(|r| r["count"].as_u64().unwrap()).collect();
    assert_eq!(counts, [2, 2, 1, 1], "{doc}");
    assert_eq!(doc["total_commands"], 6);
}

#[test]
fn by_agent_splits_each_agents_own_calls() {
    let home = home_with_history();
    let text = stats(home.path(), &["--by-category", "--by-agent"]);
    let codex = text.lines().find(|l| l.contains("codex")).unwrap();
    assert!(codex.contains("100.0%"), "{text}");
    let claude = text.lines().find(|l| l.contains("claude")).unwrap();
    assert!(
        claude.contains("66.7%") && claude.contains("33.3%"),
        "{text}"
    );

    let doc = json(home.path(), &["--by-category", "--by-agent", "--json"]);
    let rows = doc["by_agent_category"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["agent"] == "claude" && r["category"] == "read" && r["count"] == 2),
        "{doc}"
    );
}

#[test]
fn without_history_says_so() {
    let home = tempfile::tempdir().unwrap();
    assert!(stats(home.path(), &["--by-category"]).contains("No history yet"));
    let doc = json(home.path(), &["--by-category", "--json"]);
    assert_eq!(doc["by_category"].as_array().unwrap().len(), 0, "{doc}");
}
