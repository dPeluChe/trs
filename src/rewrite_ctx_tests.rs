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
fn a_claude_session_tags_the_command() {
    let session = serde_json::json!({"session_id": "s-1"});
    assert_eq!(
        rewritten(claude("git status", session), Some("claude")).as_deref(),
        Some("TRS_AGENT=claude TRS_CTX=s-1 trs git status")
    );
    let sub = serde_json::json!({"session_id": "s-1", "agent_id": "a7"});
    assert_eq!(
        rewritten(claude("git status", sub), Some("claude")).as_deref(),
        Some("TRS_AGENT=claude TRS_CTX=s-1.a7 trs git status")
    );
}

#[test]
#[cfg(not(windows))]
fn file_reads_run_as_written() {
    let session = serde_json::json!({"session_id": "s-1"});
    for cmd in [
        "cat a.rs",
        "cat a.rs 2>&1",
        "cd src && sed -n 1,9p a.rs",
        "cat a.rs | wc -l",
        "cat a > b",
    ] {
        let got = rewritten(claude(cmd, session.clone()), Some("claude"));
        assert_eq!(got, None, "{cmd}");
    }
    assert_eq!(
        rewritten(claude("git status && cat a.rs", session), Some("claude")).as_deref(),
        Some("TRS_AGENT=claude TRS_CTX=s-1 trs git status && cat a.rs")
    );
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
