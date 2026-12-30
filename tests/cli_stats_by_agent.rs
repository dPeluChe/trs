//! `trs stats --by-agent` must say which stretch of history it covers, and
//! `--days` must narrow it: the table is read as "my agents lately".

use assert_cmd::Command;

fn entry(ts: u64, agent: Option<&str>) -> String {
    let agent = agent
        .map(|a| format!(",\"agent\":\"{a}\""))
        .unwrap_or_default();
    format!("{{\"ts\":{ts},\"cmd\":\"git status\",\"in_bytes\":400,\"out_bytes\":100,\"saved_pct\":75,\"ms\":3,\"cwd\":\"/x\"{agent}}}\n")
}

fn by_agent(args: &[&str]) -> String {
    let home = tempfile::tempdir().unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let day = 86400;
    let history = [
        entry(now - 40 * day, Some("claude")),
        entry(now - 40 * day, None),
        entry(now - 60, Some("opencode")),
    ]
    .concat();
    std::fs::write(home.path().join("history.jsonl"), history).unwrap();
    let out = Command::cargo_bin("trs")
        .unwrap()
        .env("TRS_HOME", home.path())
        .args(["stats", "--by-agent"])
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn the_table_states_its_period_and_days_narrows_it() {
    let all = by_agent(&[]);
    assert!(all.contains("Period: "), "{all}");
    assert!(all.contains("(40 days)"), "{all}");
    assert!(
        all.contains("  (untagged) ") && all.contains("  claude "),
        "{all}"
    );

    let week = by_agent(&["--days", "7"]);
    assert!(week.contains("(1 day)"), "{week}");
    assert!(week.contains("opencode"), "{week}");
    assert!(
        !week.contains("  claude ") && !week.contains("  (untagged) "),
        "{week}"
    );
}

#[test]
fn json_carries_the_per_agent_rows() {
    let out = by_agent(&["--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let rows = doc["by_agent"].as_array().unwrap();
    let agents: Vec<&str> = rows.iter().map(|r| r["agent"].as_str().unwrap()).collect();
    assert_eq!(agents.len(), 3, "{out}");
    for a in ["claude", "opencode", "(untagged)"] {
        assert!(agents.contains(&a), "{a}: {out}");
    }
    assert_eq!(rows[0]["saved_bytes"], 300);
    let mut keys: Vec<&str> = rows[0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    let want = [
        "agent",
        "avg_reduction_pct",
        "bypass_count",
        "count",
        "input_bytes",
        "output_bytes",
        "saved_bytes",
        "saved_tokens",
    ];
    assert_eq!(keys, want, "{out}");
    assert_eq!(doc["total_commands"], 3);
    assert!(doc.get("top_commands").is_none(), "{out}");

    let week = by_agent(&["--json", "--days", "7"]);
    let doc: serde_json::Value = serde_json::from_str(&week).unwrap();
    assert_eq!(doc["by_agent"].as_array().unwrap().len(), 1, "{week}");
}
