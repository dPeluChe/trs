//! Claude Code loads hooks from its settings files. `trs init claude` used to
//! write `hooks.json`, which it never reads, so the hook did not run.

use crate::support;

use assert_cmd::Command;
use std::path::Path;

fn trs(home: &Path, cwd: &Path, args: &[&str]) -> std::process::Output {
    support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
        .args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("TRS_HOME", home.join("trs"))
        .output()
        .unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

const SETTINGS: &str = r#"{
  "model": "opus",
  "permissions": {
    "allow": ["Bash(trs:*)"]
  },
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "type": "command", "command": "my-guard" }
        ]
      }
    ]
  },
  "env": { "A": "1" }
}
"#;

const OLD: &str = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"/x/trs rewrite"}]}]}}"#;

#[test]
fn an_upgrade_moves_the_hook_into_the_users_settings() {
    let home = tempfile::tempdir().unwrap();
    let (h, dir) = (home.path(), home.path().join(".claude"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.json"), SETTINGS).unwrap();
    std::fs::write(dir.join("hooks.json"), OLD).unwrap();

    // What `trs upgrade` runs.
    trs(h, h, &["init", "--all", "--global", "--force"]);
    let now = read(&dir.join("settings.json"));
    assert!(now.contains("trs rewrite") && now.contains("my-guard"));
    let at = |key: &str| now.find(key).unwrap_or_else(|| panic!("{key}: {now}"));
    assert!(at("\"model\"") < at("\"permissions\"") && at("\"hooks\"") < at("\"env\""));
    assert!(!dir.join("hooks.json").exists(), "the unread file is gone");

    trs(h, h, &["init", "claude", "--global"]);
    assert_eq!(read(&dir.join("settings.json")), now, "a second run writes");

    trs(h, h, &["uninstall", "claude", "--yes"]);
    let after = read(&dir.join("settings.json"));
    assert!(!after.contains("trs rewrite") && after.contains("my-guard"));
}

#[test]
fn a_users_hook_next_to_the_old_one_survives() {
    let home = tempfile::tempdir().unwrap();
    let (h, dir) = (home.path(), home.path().join(".claude"));
    std::fs::create_dir_all(&dir).unwrap();
    let mixed = OLD.replace(
        r#""hooks":[{"type"#,
        r#""hooks":[{"type":"command","command":"mine"},{"type"#,
    );
    std::fs::write(dir.join("hooks.json"), mixed).unwrap();
    trs(h, h, &["init", "claude", "--global"]);
    let left = read(&dir.join("hooks.json"));
    assert!(left.contains("mine") && !left.contains("trs rewrite"));
}

#[test]
fn a_project_install_uses_the_personal_file() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    trs(home.path(), repo.path(), &["init", "claude"]);
    let file = repo.path().join(".claude/settings.local.json");
    assert!(read(&file).contains("trs rewrite"));
    assert!(!repo.path().join("hooks").exists());
}

#[test]
fn a_failed_install_is_a_failed_command() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join(".gemini")).unwrap();
    let commented = "{\n  // my note\n  \"theme\": \"dark\"\n}\n";
    std::fs::write(h.join(".gemini/settings.json"), commented).unwrap();
    let out = trs(h, h, &["init", "gemini", "--global"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(read(&h.join(".gemini/settings.json")), commented);
}
