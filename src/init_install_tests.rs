use super::*;

#[test]
fn substitute_trs_invocation_rewrites_command_fields() {
    let tpl = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"trs rewrite"}]}]}}"#;
    let out = substitute_trs_invocation(tpl, "/Users/x/.cargo/bin/trs");
    assert!(out.contains("\"command\":\"/Users/x/.cargo/bin/trs rewrite\""));
    assert!(!out.contains("\"command\":\"trs rewrite\""));

    let spaced = r#"{"command": "trs rewrite"}"#;
    assert!(substitute_trs_invocation(spaced, "/x/trs").contains("\"command\": \"/x/trs rewrite\""));
}

#[test]
fn a_path_the_shell_would_change_is_quoted_or_not_used() {
    for (path, quoted) in [
        ("/Users/x/.local/bin/trs", Some("/Users/x/.local/bin/trs")),
        ("/Users/María/bin/trs", Some("/Users/María/bin/trs")),
        ("/My Apps/trs", Some("'/My Apps/trs'")),
        ("/a$HOME;b`c`/trs", Some("'/a$HOME;b`c`/trs'")),
        ("/o'hara/trs", None),
        ("/a\"b/trs", None),
        ("/a\\b/trs", None),
        ("/a\nb/trs", None),
    ] {
        assert_eq!(quoted_path(path).as_deref(), quoted, "{path:?}");
    }
}

#[test]
fn substitute_trs_invocation_keeps_caller_flags() {
    let tpl = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"trs rewrite --caller codex"}]}]}}"#;
    let out = substitute_trs_invocation(tpl, "/opt/homebrew/bin/trs");
    assert!(out.contains("/opt/homebrew/bin/trs rewrite --caller codex"));
}

#[test]
fn substitute_trs_invocation_leaves_other_commands() {
    let tpl = r#"{"hooks":{"SessionStart":[{"hooks":[{"command":"notify","type":"command"}]}]}}"#;
    assert_eq!(substitute_trs_invocation(tpl, "/x/trs"), tpl);
}
