//! Codex's workspace sandbox blocks the trs history like Cursor's did:
//! `trs init codex --global` adds the trs dir to `writable_roots`, and
//! uninstall takes it back out.

use crate::support;

use assert_cmd::Command;
use std::path::Path;

fn trs(home: &Path, args: &[&str]) -> String {
    trs_in(home, home, args)
}

fn trs_in(home: &Path, cwd: &Path, args: &[&str]) -> String {
    let out = support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
        .args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env_remove("TRS_HOME")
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
    let dir = h.join(".trs").to_string_lossy().into_owned();

    trs(h, &["init", "codex", "--global"]);
    let text = std::fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("[sandbox_workspace_write]"), "{text}");
    let parsed: toml::Table = text.parse().unwrap();
    assert_eq!(
        parsed["sandbox_workspace_write"]["writable_roots"][0].as_str(),
        Some(dir.as_str()),
        "{text}"
    );
    assert!(trs(h, &["doctor"]).contains("the Codex sandbox can write the trs history"));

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

/// read-only ignores writable_roots, so a granted root must not read as fixed.
#[test]
fn doctor_warns_when_read_only_ignores_the_root() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    let cfg = h.join(".codex/config.toml");
    std::fs::write(&cfg, "sandbox_mode = \"read-only\"\n").unwrap();
    trs(h, &["init", "codex", "--global"]);
    assert!(std::fs::read_to_string(&cfg)
        .unwrap()
        .contains("writable_roots"));
    let out = trs(h, &["doctor"]);
    assert!(out.contains("read-only sandbox blocks"), "{out}");
}

/// A team's project config can switch to a permission profile.
#[test]
fn doctor_reads_the_project_codex_config() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    trs(h, &["init", "codex", "--global"]);
    assert!(trs(h, &["doctor"]).contains("the Codex sandbox can write the trs history"));
    let proj = h.join("proj");
    std::fs::create_dir_all(proj.join(".codex")).unwrap();
    std::fs::write(
        proj.join(".codex/config.toml"),
        "default_permissions = \":workspace\"\n",
    )
    .unwrap();
    let out = trs_in(h, &proj, &["doctor"]);
    assert!(out.contains("compressed but not logged"), "{out}");
}

/// With `$CODEX_HOME` set, the rules block, the hook and the sandbox grant all
/// land there, and uninstall finds them there.
#[test]
fn codex_home_is_honored_everywhere() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let custom = h.join("custom-codex");
    std::fs::create_dir_all(&custom).unwrap();
    let run = |args: &[&str]| {
        let out = support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
            .args(args)
            .current_dir(h)
            .env("HOME", h)
            .env("USERPROFILE", h)
            .env("CODEX_HOME", &custom)
            .env_remove("TRS_HOME")
            .env_remove("CODEX_SANDBOX")
            .env_remove("CURSOR_SANDBOX")
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    run(&["init", "codex", "--global"]);
    assert!(
        !h.join(".codex").exists(),
        "wrote to ~/.codex despite CODEX_HOME"
    );
    let agents = std::fs::read_to_string(custom.join("AGENTS.md")).unwrap();
    assert!(agents.contains("Terminal Output Optimization"));
    assert!(std::fs::read_to_string(custom.join("config.toml"))
        .unwrap()
        .contains("writable_roots"));
    assert!(run(&["doctor"]).contains("the Codex sandbox can write the trs history"));

    run(&["uninstall", "codex", "--yes"]);
    let left = std::fs::read_to_string(custom.join("AGENTS.md")).unwrap_or_default();
    assert!(!left.contains("Terminal Output Optimization"), "{left}");
    assert!(!std::fs::read_to_string(custom.join("config.toml"))
        .unwrap_or_default()
        .contains("writable_roots"));
}

/// The hook runs outside the sandbox, so an agent that could write over trs
/// would be out of it too. Old installs put trs in `~/.trs/bin`.
#[test]
fn the_trs_dir_is_not_granted_when_trs_itself_is_in_it() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let bin = h.join(".trs/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    let trs = bin.join(format!("trs{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(assert_cmd::cargo::cargo_bin("trs"), &trs).unwrap();
    let run = |args: &[&str]| {
        let out = support::clear_agent_homes(&mut Command::new(&trs))
            .args(args)
            .current_dir(h)
            .env("HOME", h)
            .env("USERPROFILE", h)
            .env_remove("TRS_HOME")
            .env_remove("CODEX_SANDBOX")
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let said = run(&["init", "codex", "--global"]);
    assert!(said.contains("trs itself is there"), "{said}");
    assert!(!h.join(".codex/config.toml").exists());
    let said = run(&["doctor"]);
    assert!(said.contains("trs is inside its data folder"), "{said}");
}
