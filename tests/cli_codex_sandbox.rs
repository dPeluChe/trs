//! Codex's workspace sandbox blocks the trs history like Cursor's did:
//! `trs init codex --global` adds the trs dir to `writable_roots`, and
//! uninstall takes it back out.

use assert_cmd::Command;
use std::path::Path;

fn trs(home: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("trs")
        .unwrap()
        .args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env_remove("TRS_HOME")
        .env_remove("CODEX_HOME")
        .env_remove("CODEX_SANDBOX")
        .env_remove("CURSOR_SANDBOX")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn init_and_uninstall_manage_writable_roots() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    let cfg = h.join(".codex/config.toml");
    std::fs::write(&cfg, "model = \"gpt-5\"\n").unwrap();
    let dir = h.join(".trs").to_string_lossy().replace('\\', "\\\\");

    trs(h, &["init", "codex", "--global"]);
    let text = std::fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("[sandbox_workspace_write]"), "{text}");
    assert!(text.contains(&dir), "{text}");
    assert!(trs(h, &["doctor"]).contains("agent sandbox can write the trs history"));

    trs(h, &["uninstall", "codex", "--yes"]);
    assert_eq!(
        std::fs::read_to_string(&cfg).unwrap().trim(),
        "model = \"gpt-5\""
    );
}

#[test]
fn doctor_points_a_permission_profile_at_the_line_to_add() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    let cfg = h.join(".codex/config.toml");
    trs(h, &["init", "codex", "--global"]);
    std::fs::write(&cfg, "default_permissions = \":workspace\"\n").unwrap();
    let out = trs(h, &["doctor"]);
    assert!(out.contains("compressed but not logged"), "{out}");
    assert!(out.contains("extends = \":workspace\""), "{out}");
}
