//! What `trs init` says at the end: the only part most people read.

use std::path::Path;
use std::process::{Command, Output};

fn init(home: &Path, args: &[&str]) -> Output {
    let project = home.join("project");
    std::fs::create_dir_all(&project).unwrap();
    // Devin's target depends on whether Devin.app exists on the host.
    std::fs::create_dir_all(home.join("Applications/Devin.app")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_trs"))
        .arg("init")
        .args(args)
        .current_dir(project)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("TRS_HOME", home.join(".trs"))
        .env_remove("CODEX_HOME")
        .env_remove("CLAUDE_CONFIG_DIR")
        .output()
        .unwrap()
}

/// Both streams: notes go to stderr.
fn shown(out: &Output) -> String {
    String::from_utf8_lossy(&[&out.stdout[..], &out.stderr[..]].concat()).into_owned()
}

#[test]
fn one_tool_says_where_it_went_and_to_restart() {
    let home = tempfile::tempdir().unwrap();
    let out = init(home.path(), &["claude"]);
    let text = shown(&out);
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains("trs hook installed for Claude Code at "),
        "{text}"
    );
    assert!(text.contains("restart any open Claude Code"), "{text}");

    let again = shown(&init(home.path(), &["claude"]));
    assert!(again.contains("(already configured)"), "{again}");
    assert!(!again.contains("restart any open"), "{again}");
}

#[test]
fn all_ends_with_counts_that_add_up() {
    let home = tempfile::tempdir().unwrap();
    let out = init(home.path(), &["--all", "--global"]);
    let text = shown(&out);
    assert!(out.status.success(), "{text}");
    let summary = text
        .lines()
        .find(|l| l.ends_with(" total"))
        .unwrap_or_else(|| panic!("no summary line:\n{text}"));
    let counts: Vec<usize> = summary
        .split(" · ")
        .map(|part| part.split_whitespace().next().unwrap().parse().unwrap())
        .collect();
    let (total, parts) = counts.split_last().unwrap();
    assert_eq!(parts.iter().sum::<usize>(), *total, "{summary}");
    assert!(text.contains("restart open agent sessions"), "{text}");
}

#[test]
fn a_dry_run_says_so_and_writes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let text = shown(&init(home.path(), &["--all", "--global", "--dry-run"]));
    assert!(text.contains(" would install · "), "{text}");
    assert!(text.contains("dry-run: nothing written"), "{text}");
    assert!(!text.contains("restart open agent sessions"), "{text}");
    for dir in [".claude", ".gemini", ".codex", ".config"] {
        assert!(!home.path().join(dir).exists(), "wrote {dir}");
    }
}

#[test]
fn an_unknown_tool_fails_and_lists_the_real_ones() {
    let home = tempfile::tempdir().unwrap();
    let out = init(home.path(), &["nope"]);
    let text = shown(&out);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("Unknown tool: 'nope'"), "{text}");
    assert!(text.contains("claude, gemini"), "{text}");
}
