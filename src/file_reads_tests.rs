use super::*;

fn read(ts: u64, file: &str, ctx: Option<&str>, by_tool: bool) -> FileRead {
    FileRead {
        ts,
        file: file.into(),
        ctx: ctx.map(String::from),
        by_tool,
    }
}

#[test]
fn again_needs_the_same_file_in_the_same_session() {
    let mut reads = [
        read(1, "/a", Some("s1"), false),
        read(2, "/a", Some("s1"), true),
        read(3, "/a", Some("s2"), false),
        read(4, "/a", Some("s1.sub"), false),
        read(5, "/b", None, false),
        read(6, "/b", None, false),
    ];
    let rows = per_file(&mut reads);
    let (file, a) = &rows[0];
    assert_eq!(
        (file.as_str(), a.reads, a.again, a.sessions, a.by_tool),
        ("/a", 4, 1, 3, 1)
    );
    // Without a session nobody can tell a repeat.
    assert_eq!((rows[1].1.reads, rows[1].1.again), (2, 0));
    let t = totals(&rows);
    assert_eq!((t.reads, t.files, t.again), (6, 2, 1));
}

#[test]
fn a_resumed_session_does_not_count_its_history_twice() {
    let home = tempfile::tempdir().unwrap();
    let project = home.path().join("projects/p");
    let subagents = project.join("s1/subagents");
    std::fs::create_dir_all(&subagents).unwrap();
    let call = |id: &str, name: &str| {
        serde_json::json!({
            "timestamp": "2026-12-30T10:20:30.123Z",
            "message": { "content": [{
                "type": "tool_use", "id": id, "name": name, "input": { "file_path": "/x/a.rs" },
            }]},
        })
        .to_string()
    };
    let history = call("t1", "Read") + "\n" + &call("t2", "Edit") + "\n";
    std::fs::write(project.join("s1.jsonl"), &history).unwrap();
    std::fs::write(project.join("s2.jsonl"), &history).unwrap();
    // Claude Code also stores whole API requests there, with the same ids and no date.
    let mut blob: serde_json::Value = serde_json::from_str(&call("t3", "Read")).unwrap();
    blob.as_object_mut().unwrap().remove("timestamp");
    let subagent = format!("{}\n{blob}\n", call("t3", "Read"));
    std::fs::write(subagents.join("agent-z.jsonl"), subagent).unwrap();

    let reads = from_claude(home.path(), 0, None);
    assert_eq!(reads.len(), 2, "{reads:?}");
    assert!(reads.iter().all(|r| r.ts > 0), "{reads:?}");
    let mut from: Vec<_> = reads.iter().filter_map(|r| r.ctx.as_deref()).collect();
    from.sort();
    assert_eq!(from, ["s1", "s1.z"]);
    assert!(from_claude(home.path(), 0, Some(Path::new("/other"))).is_empty());
}
