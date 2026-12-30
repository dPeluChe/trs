use super::*;

#[test]
fn test_cmd_bypasses_trs_detection() {
    assert!(cmd_bypasses_trs("TRS_SKIP=1 git status"));
    assert!(cmd_bypasses_trs("TRS_SKIP=true cargo test"));
    // Hidden behind another env-var assignment — still bypass.
    assert!(cmd_bypasses_trs("FOO=bar TRS_SKIP=1 git log"));
    assert!(cmd_bypasses_trs("A=1 B=2 TRS_SKIP=1 cargo build"));
    assert!(cmd_bypasses_trs("  TRS_SKIP=1 git status"));
    // Negatives.
    assert!(!cmd_bypasses_trs("git status"));
    assert!(!cmd_bypasses_trs("RUSTFLAGS=-C cargo build"));
    assert!(!cmd_bypasses_trs("trs git status"));
    // TRS_SKIP as a literal arg later in the line is not a bypass.
    assert!(!cmd_bypasses_trs("git log --grep TRS_SKIP=1"));
}

#[test]
fn test_cmd_bypasses_trs_disable_alias() {
    // TRS_DISABLE=1 — historically used by users as an ad-hoc
    // disable; recognize as bypass for telemetry parity with
    // TRS_SKIP=1.
    assert!(cmd_bypasses_trs("TRS_DISABLE=1 npx tsc"));
    assert!(cmd_bypasses_trs("FOO=bar TRS_DISABLE=1 cargo build"));
}

#[test]
fn test_cmd_bypasses_env_wrapped() {
    // `env [-flags] VAR=val cmd` is equivalent to `VAR=val cmd`
    // for bypass intent. Recognize the env-wrapped form too.
    assert!(cmd_bypasses_trs("env TRS_DISABLE=1 npx tsc"));
    assert!(cmd_bypasses_trs("/usr/bin/env TRS_SKIP=1 cargo build"));
    assert!(cmd_bypasses_trs("env FOO=bar TRS_DISABLE=1 npx tsc"));
    // env without the bypass marker → not a bypass.
    assert!(!cmd_bypasses_trs("env FOO=bar cargo build"));
}

fn parse_input(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("test input must be valid JSON")
}

/// Expected rewritten command for `agent`: POSIX gets the `TRS_AGENT=`
/// prefix, Windows gets none (PowerShell/cmd can't parse it — see #53).
fn agent_cmd(agent: &str, rest: &str) -> String {
    if cfg!(windows) {
        rest.to_string()
    } else {
        format!("TRS_AGENT={agent} {rest}")
    }
}

#[test]
fn test_hook_response_claude_code_format() {
    let input = parse_input(
        r#"{
            "hook_event_name":"PreToolUse",
            "tool_name":"Bash",
            "tool_input":{"command":"git status"}
        }"#,
    );
    let out = build_hook_response(&input, None).expect("should rewrite");
    assert_eq!(
        out["hookSpecificOutput"]["hookEventName"],
        serde_json::json!("PreToolUse")
    );
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        serde_json::json!(agent_cmd("claude", "trs git status"))
    );
    assert!(out["hookSpecificOutput"]["tool_input"].is_null());
    assert!(out.get("decision").is_none());
}

#[test]
fn test_hook_response_cursor_format() {
    let input = parse_input(
        r#"{
            "hook_event_name":"preToolUse",
            "tool_name":"Shell",
            "tool_input":{"command":"git status"}
        }"#,
    );
    let out = build_hook_response(&input, None).expect("should rewrite");
    assert!(out["permission"].is_null());
    assert_eq!(
        out["updated_input"]["command"],
        serde_json::json!(agent_cmd("cursor", "trs git status"))
    );
    assert!(out.get("hookSpecificOutput").is_none());
    assert!(out.get("decision").is_none());
}

#[test]
fn test_agent_flag_attributes_rewrite() {
    // `--caller droid` from the hook template must label the rewritten
    // command (Windows-safe channel; same envelope as Claude).
    let input = parse_input(
        r#"{
            "hook_event_name":"PreToolUse",
            "tool_input":{"command":"git status"}
        }"#,
    );
    let out = build_hook_response(&input, Some("droid")).expect("should rewrite");
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        serde_json::json!(agent_cmd("droid", "trs git status"))
    );
    // Unknown flag values are ignored (whitelist) — envelope label wins.
    let out = build_hook_response(&input, Some("not-a-real-agent")).expect("should rewrite");
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        serde_json::json!(agent_cmd("claude", "trs git status"))
    );
    // Devin CLI must be whitelisted — else `--caller devin-cli` silently
    // falls back to `claude` (the bug found in live validation). Regression
    // guard: keep `devin-cli` in `rewrite_gate::AGENTS`.
    let out = build_hook_response(&input, Some("devin-cli")).expect("should rewrite");
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        serde_json::json!(agent_cmd("devin-cli", "trs git status"))
    );
}

#[test]
fn test_hook_response_unknown_event_fails_open() {
    // A 4th client with its own envelope must get NO response (the
    // original command runs unchanged), never a Claude-shaped guess.
    let input = parse_input(
        r#"{
            "hook_event_name":"beforeShellExecution",
            "tool_input":{"command":"git status"}
        }"#,
    );
    assert!(build_hook_response(&input, None).is_none());
}

#[test]
fn test_hook_event_parse_mapping() {
    assert!(matches!(
        HookEvent::parse("PreToolUse"),
        HookEvent::ClaudePreToolUse
    ));
    // Missing field stays Claude for back-compat.
    assert!(matches!(HookEvent::parse(""), HookEvent::ClaudePreToolUse));
    assert!(matches!(
        HookEvent::parse("BeforeTool"),
        HookEvent::GeminiBeforeTool
    ));
    assert!(matches!(
        HookEvent::parse("preToolUse"),
        HookEvent::CursorPreToolUse
    ));
    // Anything explicitly different is a new client, not Claude.
    assert!(matches!(
        HookEvent::parse("PostToolUse"),
        HookEvent::Unknown
    ));
    assert!(matches!(HookEvent::parse("pretooluse"), HookEvent::Unknown));
}

#[test]
fn test_hook_response_gemini_format() {
    let input = parse_input(
        r#"{
            "hook_event_name":"BeforeTool",
            "tool_name":"run_shell_command",
            "tool_input":{"command":"cargo build"}
        }"#,
    );
    let out = build_hook_response(&input, None).expect("should rewrite");
    // Gemini ignores a hook `allow`, so none is sent.
    assert!(out["decision"].is_null());
    assert_eq!(
        out["hookSpecificOutput"]["tool_input"]["command"],
        serde_json::json!(agent_cmd("gemini", "trs cargo build"))
    );
    assert!(out["hookSpecificOutput"]["updatedInput"].is_null());
}

#[test]
fn test_agent_label_antigravity_env_disambiguates_claude_envelope() {
    // The wire envelope is shared between Claude and Antigravity (jetski).
    // The agent gets relabeled to "antigravity" only when the env var
    // is present at hook-invocation time.
    assert_eq!(HookEvent::ClaudePreToolUse.agent_label_for(false), "claude");
    // Codex rides the same PreToolUse envelope; TRS_AGENT=codex (set by
    // the codex hook command) attributes it correctly, and wins even if
    // the antigravity env happens to be present.
    assert_eq!(
        HookEvent::ClaudePreToolUse.agent_label_from(false, Some("codex")),
        "codex"
    );
    assert_eq!(
        HookEvent::ClaudePreToolUse.agent_label_from(true, Some("codex")),
        "codex"
    );
    assert_eq!(
        HookEvent::ClaudePreToolUse.agent_label_from(false, None),
        "claude"
    );
    // VS Code Copilot also speaks PreToolUse; its hook sets
    // TRS_AGENT=vscode. Unknown env values must NOT relabel.
    assert_eq!(
        HookEvent::ClaudePreToolUse.agent_label_from(false, Some("vscode")),
        "vscode"
    );
    assert_eq!(
        HookEvent::ClaudePreToolUse.agent_label_from(false, Some("something-else")),
        "claude"
    );
    assert_eq!(
        HookEvent::ClaudePreToolUse.agent_label_for(true),
        "antigravity"
    );
    // Gemini/Cursor labels are unaffected by the agy env var.
    assert_eq!(HookEvent::GeminiBeforeTool.agent_label_for(true), "gemini");
    assert_eq!(HookEvent::CursorPreToolUse.agent_label_for(true), "cursor");
}

#[test]
fn test_hook_response_default_is_claude_format() {
    // Missing / unknown hook_event_name defaults to Claude's shape.
    let input = parse_input(r#"{"tool_input":{"command":"git status"}}"#);
    let out = build_hook_response(&input, None).expect("should rewrite");
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        serde_json::json!(agent_cmd("claude", "trs git status"))
    );
    assert!(out.get("decision").is_none());
}

#[test]
fn test_hook_response_no_rewrite_returns_none() {
    let input = parse_input(
        r#"{
            "hook_event_name":"PreToolUse",
            "tool_input":{"command":"echo hello"}
        }"#,
    );
    assert!(build_hook_response(&input, None).is_none());
}

#[test]
fn test_hook_response_missing_command_returns_none() {
    let input = parse_input(r#"{"hook_event_name":"BeforeTool"}"#);
    assert!(build_hook_response(&input, None).is_none());
}

#[test]
fn test_hook_response_chain_preserved_across_formats() {
    // Chain-aware rewrite applies in every format. Each trs-invoking
    // segment carries its own TRS_AGENT= prefix — an env assignment on
    // the first segment never reaches the later ones (`VAR=x cd a &&
    // trs b` runs trs untagged), and `cd` needs no tag at all.
    let claude = parse_input(
        r#"{
            "hook_event_name":"PreToolUse",
            "tool_input":{"command":"cd /tmp && git status && cargo test"}
        }"#,
    );
    let gemini = parse_input(
        r#"{
            "hook_event_name":"BeforeTool",
            "tool_input":{"command":"cd /tmp && git status && cargo test"}
        }"#,
    );
    // Per-segment expectation, platform-aware (Windows emits no prefix).
    let chain = |agent: &str| {
        ["cd /tmp", "trs git status", "trs cargo test"]
            .iter()
            .map(|s| {
                if s.starts_with("trs ") {
                    agent_cmd(agent, s)
                } else {
                    s.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" && ")
    };
    assert_eq!(
        build_hook_response(&claude, None).unwrap()["hookSpecificOutput"]["updatedInput"]
            ["command"],
        serde_json::json!(chain("claude"))
    );
    assert_eq!(
        build_hook_response(&gemini, None).unwrap()["hookSpecificOutput"]["tool_input"]["command"],
        serde_json::json!(chain("gemini"))
    );
}

#[test]
fn tag_with_agent_skips_posix_prefix_on_windows() {
    // POSIX: env-var prefix (the shell strips it before exec).
    assert_eq!(
        tag_with_agent_for("trs git status", "claude", false),
        "TRS_AGENT=claude trs git status"
    );
    // Windows: no prefix — PowerShell/cmd would treat `TRS_AGENT=claude`
    // as a bogus command name (issue #53).
    assert_eq!(
        tag_with_agent_for("trs git status", "claude", true),
        "trs git status"
    );
    // Already tagged → unchanged on either platform.
    assert_eq!(
        tag_with_agent_for("TRS_AGENT=claude trs git status", "claude", false),
        "TRS_AGENT=claude trs git status"
    );
}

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

/// Checked on real Claude Code: with `command` alone, a `run_in_background`
/// call ran in the foreground.
#[test]
fn a_rewrite_keeps_every_other_input_field() {
    let input = serde_json::json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {
            "command": "git status",
            "description": "check",
            "timeout": 5000,
            "run_in_background": true
        }
    });
    let out = build_hook_response(&input, Some("claude")).unwrap();
    let updated = &out["hookSpecificOutput"]["updatedInput"];
    assert_eq!(updated["command"], agent_cmd("claude", "trs git status"));
    assert_eq!(updated["description"], "check");
    assert_eq!(updated["timeout"], 5000);
    assert_eq!(updated["run_in_background"], true);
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
