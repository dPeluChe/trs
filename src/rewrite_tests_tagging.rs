//! The label each agent's runs carry, and what its hook is answered.

use super::tests::{agent_cmd, parse_input};
use super::*;

#[test]
fn tagging_leaves_operators_and_trs_inside_quotes_alone() {
    assert_eq!(
        tag_with_agent_for("trs git commit -m \"a && b trs c\"", "claude", false),
        "TRS_AGENT=claude trs git commit -m \"a && b trs c\""
    );
    // A quoted ` && trs ` once got its own tag inside the commit message.
    let cmd = "cargo test && git commit -m \"a && trs notes\"";
    let tagged = tag_with_agent_for(
        &crate::rewrite_decide::maybe_rewrite(cmd).unwrap(),
        "x",
        false,
    );
    assert_eq!(
        tagged,
        "TRS_AGENT=x trs cargo test && TRS_AGENT=x trs git commit -m \"a && trs notes\""
    );
    assert!(crate::rewrite_guard::rewrite_is_sound(cmd, &tagged));
    assert_eq!(
        tag_with_agent_for("cd x && trs git status", "claude", false),
        "cd x && TRS_AGENT=claude trs git status"
    );
}

/// Shipped in 0.11.0: a file written through a heredoc got `TRS_AGENT=... ` in it
/// when its text had the word `trs` and an ` && `.
#[test]
fn a_heredoc_body_is_never_tagged() {
    for cmd in [
        "cat > a.rs <<'E'\n// trs prints\nif a && b {}\nE",
        "cat > a.md <<'E'\nrun it with && trs git status\nE",
        "python3 - <<'E'\ns = 'x && y' # trs note\nE",
        "trs git status && cat <<E\na && trs b\nE",
        "trs git status\ntrs git log && trs git diff",
    ] {
        let call = serde_json::json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "session_id": "s-1",
            "tool_input": {"command": cmd},
        });
        assert_eq!(build_hook_response(&call, Some("claude")), None, "{cmd}");
    }
}

#[test]
fn only_a_segment_that_runs_trs_is_tagged() {
    let tag = |cmd| tag_with_agent_for(cmd, "x", false);
    assert_eq!(tag("grep trs file"), "grep trs file");
    assert_eq!(
        tag("cat trs && A=1 trs git status"),
        "cat trs && TRS_AGENT=x A=1 trs git status"
    );
    assert_eq!(
        tag("time trs cargo test"),
        "TRS_AGENT=x time trs cargo test"
    );
}

#[test]
fn copilot_cli_is_told_apart_from_vscode_by_its_env_marker() {
    // One ~/.copilot/hooks/trs.json serves both, so both say `--caller vscode`.
    assert_eq!(label_for_host("vscode", Some("1")), "copilot-cli");
    assert_eq!(label_for_host("vscode", None), "vscode");
    assert_eq!(label_for_host("vscode", Some("0")), "vscode");
    // Only the shared file's label is refined; other callers are left alone.
    assert_eq!(label_for_host("claude", Some("1")), "claude");
    assert!(crate::rewrite_gate::policy("copilot-cli").is_some());
}

#[test]
fn a_trailing_comment_is_text_not_commands() {
    use crate::rewrite_decide::maybe_rewrite;
    assert_eq!(
        maybe_rewrite("git status # && git log").as_deref(),
        Some("trs git status # && git log")
    );
    assert_eq!(maybe_rewrite("echo a # x && git status"), None);
    assert_eq!(maybe_rewrite("# just a note"), None);
    // `#` inside quotes or glued to a word is not a comment.
    assert_eq!(
        maybe_rewrite("git log --grep='#12'").as_deref(),
        Some("trs git log --grep='#12'")
    );
    assert_eq!(
        maybe_rewrite("git log $#").as_deref(),
        Some("trs git log $#")
    );
}

#[test]
fn git_inside_a_claude_worktree_is_left_unwrapped() {
    let wt = Some("/repo/.claude/worktrees/feat/src");
    assert!(git_in_claude_worktree(wt, "git status"));
    assert!(git_in_claude_worktree(wt, "cd x && FOO=1 git log -3"));
    assert!(git_in_claude_worktree(wt, "/usr/bin/git diff"));
    assert!(!git_in_claude_worktree(wt, "cargo test"));
    assert!(!git_in_claude_worktree(Some("/repo/src"), "git status"));
    assert!(!git_in_claude_worktree(None, "git status"));
}

/// Checked on real Claude Code: with `command` alone, the other fields were lost.
#[test]
fn a_rewrite_keeps_every_other_input_field() {
    let input = serde_json::json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {
            "command": "git status",
            "description": "check",
            "timeout": 5000,
            "run_in_background": false
        }
    });
    let out = build_hook_response(&input, Some("claude")).unwrap();
    let updated = &out["hookSpecificOutput"]["updatedInput"];
    assert_eq!(updated["command"], agent_cmd("claude", "trs git status"));
    assert_eq!(updated["description"], "check");
    assert_eq!(updated["timeout"], 5000);
    assert_eq!(updated["run_in_background"], false);
}

#[test]
fn a_cursor_rewrite_keeps_the_working_directory() {
    let input = serde_json::json!({
        "hook_event_name": "preToolUse",
        "tool_name": "Shell",
        "tool_input": { "command": "git status", "working_directory": "/repo" }
    });
    let out = build_hook_response(&input, Some("cursor")).unwrap();
    assert_eq!(out["updated_input"]["working_directory"], "/repo");
    assert_eq!(
        out["updated_input"]["command"],
        agent_cmd("cursor", "trs git status")
    );
}

#[test]
fn grok_running_claudes_hook_gets_no_rewrite() {
    let input = serde_json::json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "run_terminal_command",
        "tool_input": { "command": "git status", "description": "check" }
    });
    assert!(build_hook_response(&input, None).is_none());
}

#[test]
fn trae_keeps_its_other_input_fields_and_gets_no_decision() {
    let input = serde_json::json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "RunCommand",
        "tool_input": { "command": "git status", "description": "check", "timeout": 5 }
    });
    let out = build_hook_response(&input, Some("trae")).unwrap();
    let hook = &out["hookSpecificOutput"];
    assert_eq!(
        hook["updatedInput"]["command"],
        agent_cmd("trae", "trs git status")
    );
    assert_eq!(hook["updatedInput"]["description"], "check");
    assert_eq!(hook["updatedInput"]["timeout"], 5);
    assert!(hook.get("permissionDecision").is_none());
}

#[test]
fn vibe_is_answered_in_its_own_shape_whatever_its_event_is_called() {
    for event in ["pre_tool", "PreToolUse", ""] {
        let input = serde_json::json!({
            "hook_event_name": event,
            "tool_name": "bash",
            "tool_input": { "command": "git status", "timeout": 5 }
        });
        let out = build_hook_response(&input, Some("vibe")).unwrap();
        assert_eq!(out["hook_specific_output"]["tool_input"]["timeout"], 5);
        assert_eq!(
            out["hook_specific_output"]["tool_input"]["command"],
            agent_cmd("vibe", "trs git status")
        );
        assert!(out.get("hookSpecificOutput").is_none());
        assert!(out.get("decision").is_none());
    }
}

#[test]
fn a_command_the_agent_already_prefixed_with_trs_still_gets_its_label() {
    let input = parse_input(
        r#"{"hook_event_name":"PreToolUse","tool_input":{"command":"trs git status && trs cat README.md"}}"#,
    );
    let out = build_hook_response(&input, Some("codex"));
    if cfg!(windows) {
        assert!(
            out.is_none(),
            "no POSIX tag on Windows, so nothing to change"
        );
        return;
    }
    assert_eq!(
        out.expect("should tag")["hookSpecificOutput"]["updatedInput"]["command"],
        serde_json::json!("TRS_AGENT=codex trs git status && TRS_AGENT=codex trs cat README.md")
    );
}

#[test]
fn an_already_tagged_command_is_left_alone() {
    let input = parse_input(
        r#"{"hook_event_name":"PreToolUse","tool_input":{"command":"TRS_AGENT=codex trs git status"}}"#,
    );
    assert!(build_hook_response(&input, Some("codex")).is_none());
}
