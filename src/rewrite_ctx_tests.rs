//! The session tag the hook adds for the repeated-output marker.
use super::*;

fn rewritten(envelope: serde_json::Value, caller: Option<&str>) -> Option<String> {
    let out = build_hook_response(&envelope, caller)?;
    let input = &out["hookSpecificOutput"]["updatedInput"];
    input["command"].as_str().map(str::to_string)
}

fn claude(cmd: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut j = serde_json::json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": cmd},
    });
    if let serde_json::Value::Object(m) = extra {
        j.as_object_mut().unwrap().extend(m);
    }
    j
}

#[test]
#[cfg(not(windows))]
fn a_claude_session_tags_the_command_and_wraps_file_reads() {
    let session = serde_json::json!({"session_id": "s-1"});
    assert_eq!(
        rewritten(claude("git status", session.clone()), Some("claude")).as_deref(),
        Some("TRS_AGENT=claude TRS_CTX=s-1 trs git status")
    );
    assert_eq!(
        rewritten(
            claude("cd src && sed -n 1,9p a.rs", session.clone()),
            Some("claude")
        )
        .as_deref(),
        Some("cd src && TRS_AGENT=claude TRS_CTX=s-1 trs sed -n 1,9p a.rs")
    );
    assert_eq!(
        rewritten(claude("git status && cat a.rs", session.clone()), Some("claude")).as_deref(),
        Some("TRS_AGENT=claude TRS_CTX=s-1 trs git status && TRS_AGENT=claude TRS_CTX=s-1 trs cat a.rs")
    );
    let sub = serde_json::json!({"session_id": "s-1", "agent_id": "a7"});
    assert_eq!(
        rewritten(claude("cat a.rs", sub), Some("claude")).as_deref(),
        Some("TRS_AGENT=claude TRS_CTX=s-1.a7 trs cat a.rs")
    );
}

#[test]
#[cfg(not(windows))]
fn a_read_with_its_stderr_folded_or_dropped_is_still_wrapped() {
    let session = serde_json::json!({"session_id": "s-1"});
    for tail in ["2>&1", "2>/dev/null"] {
        let cmd = format!("cat a.rs {tail}");
        let want = format!("TRS_AGENT=claude TRS_CTX=s-1 trs cat a.rs {tail}");
        let got = rewritten(claude(&cmd, session.clone()), Some("claude"));
        assert_eq!(got.as_deref(), Some(want.as_str()));
    }
}

#[test]
fn without_a_session_file_reads_stay_unwrapped() {
    assert_eq!(
        rewritten(claude("cat a.rs", serde_json::json!({})), None),
        None
    );
    // A pipe or a redirect is never wrapped, session or not.
    let session = serde_json::json!({"session_id": "s-1"});
    assert_eq!(
        rewritten(claude("cat a.rs | wc -l", session.clone()), None),
        None
    );
    assert_eq!(rewritten(claude("cat a > b", session), None), None);
}

#[test]
fn other_agents_get_no_session_tag() {
    let session = serde_json::json!({"session_id": "s-1"});
    let out = rewritten(claude("git status", session.clone()), Some("droid"));
    assert!(out.is_some_and(|c| !c.contains("TRS_CTX")));
    assert_eq!(rewritten(claude("cat a.rs", session), Some("droid")), None);
}

#[test]
fn the_guard_accepts_the_tag_only_at_a_segment_head() {
    use crate::rewrite_guard::rewrite_is_sound;
    assert!(rewrite_is_sound(
        "git status",
        "TRS_AGENT=claude TRS_CTX=s-1.a7 trs git status"
    ));
    assert!(!rewrite_is_sound(
        "git status",
        "TRS_CTX=../x trs git status"
    ));
    assert!(!rewrite_is_sound(
        "git status",
        "trs TRS_CTX=s-1 git status"
    ));
}

#[test]
fn claude_searches_run_unwrapped_because_its_shell_defines_them() {
    let run = |cmd: &str, caller: &str| {
        rewritten(claude(cmd, serde_json::json!({})), Some(caller))
            .is_some_and(|r| r.contains("trs grep") || r.contains("trs find"))
    };
    for cmd in [
        "grep -rP foo src",
        "find . -name a.rs",
        "cd src && grep -r foo .",
    ] {
        assert!(!run(cmd, "claude"), "{cmd}");
        assert!(run(cmd, "codex"), "{cmd}");
    }
    let mixed = claude("git status && grep -r foo .", serde_json::json!({}));
    let mixed = rewritten(mixed, Some("claude")).unwrap();
    assert!(mixed.contains("trs git status") && mixed.ends_with("&& grep -r foo ."));
}

#[test]
fn a_background_command_runs_as_written() {
    let mut call = claude("cargo test", serde_json::json!({}));
    assert!(rewritten(call.clone(), Some("claude")).is_some());
    call["tool_input"]["run_in_background"] = true.into();
    assert_eq!(rewritten(call, Some("claude")), None);
}
