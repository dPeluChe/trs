use crate::support;

use assert_cmd::Command;

fn doctor(args: &[&str]) -> String {
    let home = tempfile::tempdir().unwrap();
    let output = support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
        .args(args)
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env_remove("CODEX_HOME")
        .env("TRS_HOME", home.path())
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn test_doctor_runs_successfully() {
    let stdout = doctor(&["doctor"]);
    for text in ["TRS Doctor", "trs binary", "passed"] {
        assert!(stdout.contains(text), "lost {text:?}: {stdout}");
    }
}

#[test]
fn test_doctor_json_output() {
    let stdout = doctor(&["doctor", "--json"]);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert!(parsed["checks"].is_array());
    assert!(parsed["summary"]["total"].as_u64().unwrap() >= 8);
    assert!(parsed["summary"].get("healthy").is_some());
}

#[test]
fn test_doctor_shows_check_markers() {
    let stdout = doctor(&["doctor"]);

    assert!(stdout.contains('\u{2713}'), "expected ✓ markers in output");
}

#[test]
fn test_doctor_shows_sub_details() {
    let stdout = doctor(&["doctor"]);

    let version = format!("version: {}", env!("CARGO_PKG_VERSION"));
    assert!(stdout.contains(&version), "expected {version}: {stdout}");
    assert!(stdout.contains("path:"), "expected path sub-detail");
}

#[test]
fn a_new_install_has_a_writable_history() {
    let home = tempfile::tempdir().unwrap();
    let out = assert_cmd::Command::cargo_bin("trs")
        .unwrap()
        .arg("doctor")
        .env("TRS_HOME", home.path().join("not-yet"))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("history writable"), "{text}");
}

/// A home with one session of the project at `cwd`, named as Claude Code names it.
fn home_with_session(cwd: &std::path::Path) -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let folder: String = cwd
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let dir = home.path().join(".claude/projects").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let lines = [
        r#"{"attachment":{"type":"deferred_tools_delta","addedNames":["mcp__db__query"],"addedLines":["mcp__db__query"]}}"#,
        r#"{"timestamp":"2026-12-30T10:00:00Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"1","name":"Bash","input":{"command":"git status"}}]}}"#,
    ];
    std::fs::write(dir.join("s.jsonl"), lines.join("\n")).unwrap();
    home
}

fn trs_in(cwd: &std::path::Path, home: &std::path::Path, args: &[&str]) -> std::process::Output {
    support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
        .args(args)
        .current_dir(cwd.canonicalize().unwrap())
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("TRS_HOME", home.join(".trs"))
        .output()
        .unwrap()
}

// Windows adds a `\\?\` prefix to a canonical path, which Claude Code never writes.
#[cfg(unix)]
#[test]
fn context_and_discover_find_a_project_with_symbols_in_its_path() {
    let base = tempfile::tempdir().unwrap();
    let cwd = base.path().join("_code_/my.app");
    std::fs::create_dir_all(&cwd).unwrap();
    let home = home_with_session(&cwd);

    let out = trs_in(&cwd, home.path(), &["doctor", "--context"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    let row = text.lines().find(|l| l.contains("  db ")).unwrap();
    assert!(row.ends_with("none"), "{text}");

    let out = trs_in(&cwd, home.path(), &["doctor"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("carries 1 MCP server and 0 skills"), "{text}");

    let out = trs_in(&cwd, home.path(), &["discover"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("git status"), "{text}");
}

#[test]
fn context_without_a_session_says_so() {
    let (cwd, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let out = trs_in(cwd.path(), home.path(), &["doctor", "--context"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no Claude Code session"));
}

#[test]
fn codex_with_rules_but_no_hook_is_reported() {
    let home = tempfile::tempdir().unwrap();
    let codex = home.path().join(".codex");
    std::fs::create_dir_all(&codex).unwrap();
    let doctor = || {
        let out = support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
            .arg("doctor")
            .current_dir(home.path())
            .env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .env("TRS_HOME", home.path().join(".trs"))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let warning = "Codex has the trs rules but no rewrite hook";
    assert!(!doctor().contains(warning));
    std::fs::write(codex.join("AGENTS.md"), "# trs (Token-Reducing Shell)\n").unwrap();
    assert!(doctor().contains(warning), "{}", doctor());
    let hook = r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"trs rewrite --caller codex"}]}]}}"#;
    std::fs::write(codex.join("hooks.json"), hook).unwrap();
    assert!(!doctor().contains(warning));
}

/// A minimal Linux image has no `which`, so doctor cannot ask it.
#[cfg(unix)]
#[test]
fn doctor_finds_trs_with_nothing_else_in_the_path() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let (one, two) = (dir.path().join("one"), dir.path().join("two"));
    let trs = assert_cmd::cargo::cargo_bin("trs");
    for bin in [&one, &two] {
        std::fs::create_dir(bin).unwrap();
        symlink(&trs, bin.join("trs")).unwrap();
    }
    let path_check = |path: &[&std::path::Path]| {
        let mut cmd = Command::cargo_bin("trs").unwrap();
        let out = cmd
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("HOME", dir.path())
            .args(["doctor", "--json"])
            .output()
            .unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let checks = doc["checks"].as_array().unwrap();
        let check = checks.iter().find(|c| c["name"] == "PATH").unwrap();
        format!("{} {}", check["status"], check["detail"]).replace('"', "")
    };
    assert_eq!(path_check(&[&one]), "pass trs in PATH");
    assert_eq!(
        path_check(&[&one, &two]),
        "warn multiple trs binaries found"
    );
    assert_eq!(path_check(&[&one, &one]), "warn duplicate PATH entries");
    assert_eq!(path_check(&[dir.path()]), "fail trs not found in PATH");
}
