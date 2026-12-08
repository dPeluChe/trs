use super::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("trs-repeat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn seen(dir: &Path, key: &str, print: &str, at: u64) -> Option<u64> {
    check_in(dir, key, print.to_string(), at).map(|e| e.at)
}

#[test]
fn a_second_identical_output_is_found_and_a_changed_one_is_not() {
    let dir = tmp("seen");
    let a = fingerprint(&["/r", "cat x", "0", "body", ""]);
    let b = fingerprint(&["/r", "cat x", "0", "body changed", ""]);
    assert_eq!(seen(&dir, "s1", &a, 100), None);
    assert_eq!(seen(&dir, "s1", &a, 200), Some(100));
    assert_eq!(seen(&dir, "s1", &b, 300), None);
    // Another context never saw it.
    assert_eq!(seen(&dir, "s1.agent7", &a, 400), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_full_text_is_saved_once_and_saved_again_only_when_gone() {
    let dir = tmp("path");
    let p = fingerprint(&["x"]);
    seen(&dir, "s1", &p, 1);
    let first = dir.join("full.log");
    std::fs::write(&first, "raw").unwrap();
    let saved = || Some(first.to_string_lossy().into_owned());
    let e = check_in(&dir, "s1", p.clone(), 2).unwrap();
    assert_eq!(e.full_text(saved), saved());
    let e = check_in(&dir, "s1", p.clone(), 3).unwrap();
    assert_eq!(e.at, 1);
    assert_eq!(e.full_text(|| panic!("saved twice")), saved());
    std::fs::remove_file(&first).unwrap();
    let e = check_in(&dir, "s1", p, 4).unwrap();
    assert_eq!(e.full_text(|| Some("new".into())).as_deref(), Some("new"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exit_code_and_directory_are_part_of_the_output() {
    let ok = fingerprint(&["/r", "cargo test", "0", "x", ""]);
    assert_ne!(ok, fingerprint(&["/r", "cargo test", "1", "x", ""]));
    assert_ne!(ok, fingerprint(&["/other", "cargo test", "0", "x", ""]));
}

#[test]
fn a_boundary_split_across_two_chunks_is_found() {
    let mut text = vec![b'x'; 64 * 1024 - 10];
    text.extend_from_slice(COMPACTED);
    assert!(contains(&text[..], COMPACTED));
    assert!(!contains(&text[..text.len() - 1], COMPACTED));
}

#[test]
fn a_compaction_forgets_the_session_and_its_subagents_only() {
    let dir = tmp("compact");
    let transcript = dir.join("t.jsonl");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&transcript, "{\"type\":\"user\"}\n").unwrap();
    sync_in(&dir, "s1", &transcript);
    let p = fingerprint(&["x"]);
    seen(&dir, "s1", &p, 1);
    seen(&dir, "s1.agent7", &p, 1);
    seen(&dir, "s2", &p, 1);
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
    assert_eq!(seen(&dir, "s1", &p, 2), None);
    assert_eq!(seen(&dir, "s1.agent7", &p, 2), None);
    assert_eq!(seen(&dir, "s2", &p, 2), Some(1));
    // The boundary is only read once.
    sync_in(&dir, "s1", &transcript);
    assert_eq!(seen(&dir, "s1", &p, 3), Some(2));
    // A subagent's own compaction forgets only that subagent.
    let own = dir.join("own.jsonl");
    std::fs::write(&own, "{}\n").unwrap();
    sync_in(&dir, "s1.agent7", &own);
    seen(&dir, "s1.agent7", &p, 4);
    std::fs::write(&own, "{}\n{\"subtype\":\"compact_boundary\"}\n").unwrap();
    sync_in(&dir, "s1.agent7", &own);
    assert_eq!(seen(&dir, "s1.agent7", &p, 5), None);
    assert_eq!(seen(&dir, "s1", &p, 5), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn keys_come_from_the_envelope_and_reject_anything_path_like() {
    // No transcript_path: nothing is read or written.
    let j = serde_json::json!({"session_id": "abc-1", "agent_id": "a7"});
    assert_eq!(enter_context(&j).as_deref(), Some("abc-1.a7"));
    let j = serde_json::json!({"session_id": "abc-1"});
    assert_eq!(enter_context(&j).as_deref(), Some("abc-1"));
    let j = serde_json::json!({"session_id": "../etc"});
    assert_eq!(enter_context(&j), None);
    assert!(valid_key("abc-1.a7"));
    assert!(!valid_key("a.b.c"));
    assert!(!valid_key("a/b"));
    assert!(!valid_key(""));
}
