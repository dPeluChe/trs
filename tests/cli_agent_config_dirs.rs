//! An agent moved by its env var reads its config from the new dir, so trs
//! must install, find and uninstall there and never write the default one.

use crate::support;

use assert_cmd::Command;
use std::path::Path;

fn trs(home: &Path, env: &[(&str, &Path)], args: &[&str]) {
    let mut c = Command::cargo_bin("trs").unwrap();
    support::clear_agent_homes(&mut c)
        .args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("TRS_HOME", home.join("trs"))
        .envs(env.iter().copied())
        .output()
        .unwrap();
}

fn mentions_trs(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let p = e.path();
            if p.is_dir() {
                mentions_trs(&p)
            } else {
                std::fs::read_to_string(&p).is_ok_and(|t| t.contains("trs"))
            }
        })
    })
}

/// (agent, var, value under the temp home, where trs writes, default dir).
fn case(agent: &str, var: &str, custom: &str, written: &str, default: &str) {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let value = h.join(custom);
    std::fs::create_dir_all(&value).unwrap();
    let env = [(var, value.as_path())];
    trs(h, &env, &["init", agent, "--global"]);
    assert!(
        mentions_trs(&h.join(written)),
        "{agent}: nothing in {written}"
    );
    assert!(!h.join(default).exists(), "{agent}: wrote {default}");
    trs(h, &env, &["uninstall", agent, "--yes"]);
    assert!(
        !mentions_trs(&h.join(written)),
        "{agent}: uninstall left trs in {written}"
    );
}

#[test]
fn claude_follows_claude_config_dir() {
    case("claude", "CLAUDE_CONFIG_DIR", "cc", "cc", ".claude");
}

#[test]
fn gemini_follows_gemini_cli_home() {
    case("gemini", "GEMINI_CLI_HOME", "g", "g/.gemini", ".gemini");
}

#[test]
fn opencode_follows_xdg_config_home() {
    case(
        "opencode",
        "XDG_CONFIG_HOME",
        "xdg",
        "xdg/opencode",
        ".config/opencode",
    );
}

#[test]
fn pi_follows_pi_coding_agent_dir() {
    case("pi", "PI_CODING_AGENT_DIR", "piagent", "piagent", ".pi");
}

/// Gemini and Antigravity share GEMINI.md only while Gemini sits in $HOME:
/// with GEMINI_CLI_HOME set, each gets its own and neither is written twice.
#[test]
fn antigravity_keeps_home_gemini_md_when_gemini_moved() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let moved = h.join("g");
    std::fs::create_dir_all(&moved).unwrap();
    let env = [("GEMINI_CLI_HOME", moved.as_path())];
    trs(h, &env, &["init", "antigravity", "--global"]);
    assert!(
        mentions_trs(&h.join(".gemini")),
        "antigravity left ~/.gemini"
    );
    assert!(
        !mentions_trs(&moved),
        "antigravity followed GEMINI_CLI_HOME"
    );
    trs(h, &env, &["init", "gemini", "--global"]);
    assert!(mentions_trs(&moved.join(".gemini")));
}
