//! A config trs cannot read stays as it is: it was taken for an empty file, and
//! `trs init` and `trs output-saver --install` wrote their own text over it. And
//! a dry run leaves every file as it is.

use crate::support;

use assert_cmd::Command;
use std::path::Path;
use std::process::Output;

/// Files of the user, in their home and in the project.
const HOME: [&str; 17] = [
    ".claude/CLAUDE.md",
    ".claude/settings.json",
    ".codex/AGENTS.md",
    ".codex/config.toml",
    ".codex/hooks.json",
    ".config/kilo/AGENTS.md",
    ".config/opencode/AGENTS.md",
    ".copilot/hooks/trs.json",
    ".cursor/hooks.json",
    ".cursor/sandbox.json",
    ".factory/AGENTS.md",
    ".factory/settings.json",
    ".gemini/GEMINI.md",
    ".gemini/settings.json",
    ".hermes/config.yaml",
    ".openclaw/openclaw.json",
    ".vibe/hooks.toml",
];
const PROJECT: [&str; 4] = [
    "AGENTS.md",
    ".windsurfrules",
    ".claude/settings.json",
    ".gemini/settings.json",
];

fn trs(home: &Path, args: &[&str]) -> Output {
    support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
        .args(args)
        .current_dir(home.join("project"))
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("TRS_HOME", home.join("trs"))
        .env_remove("HERMES_HOME")
        .env_remove("VIBE_HOME")
        .output()
        .unwrap()
}

#[test]
fn no_command_writes_over_a_config_it_cannot_read() {
    let latin1 = b"# Mine, in espa\xf1ol\n".to_vec();
    let utf16: Vec<u8> = "\u{feff}# Mine, from PowerShell\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    for mine in [latin1, utf16] {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let project = PROJECT.map(|file| format!("project/{file}"));
        let files = || HOME.into_iter().chain(project.iter().map(String::as_str));
        for file in files() {
            support::write_file(home, file, "");
            std::fs::write(home.join(file), &mine).unwrap();
        }
        for (args, code) in [
            (&["output-saver", "--install"][..], 1),
            (&["output-saver", "--refresh"], 0),
            (&["output-saver", "--remove"], 1),
            (&["init", "--all", "--global"], 1),
            (&["init", "--all", "--global", "--replace"], 1),
            (&["init", "--all"], 1),
            (&["init", "codex", "--global"], 1),
            (&["init", "zed"], 1),
            (&["uninstall", "--output-saver", "--yes"], 1),
            (&["uninstall", "--all", "--yes"], 1),
        ] {
            let out = trs(home, args);
            let said = format!("{args:?}: {out:?}");
            for file in files() {
                let now = std::fs::read(home.join(file)).unwrap_or_default();
                assert!(now == mine, "{file} changed\n{said}");
            }
            assert_eq!(out.status.code(), Some(code), "{said}");
        }
    }
}

#[test]
fn what_is_left_says_which_file_and_why() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    support::write_file(home, "project/x", "");
    support::write_file(home, ".claude/CLAUDE.md", "");
    std::fs::write(home.join(".claude/CLAUDE.md"), b"espa\xf1ol").unwrap();
    for args in [
        &["output-saver", "claude", "--install"][..],
        &["uninstall", "claude", "--output-saver", "--dry-run"],
    ] {
        let out = trs(home, args);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(
            said.contains("CLAUDE.md, left as it is"),
            "{args:?}: {said}"
        );
    }
    assert!(!home.join(".claude/trs.md").exists(), "half an install");
}

/// With Claude Code already set up, it wrote `trs.md` and its import line.
#[test]
fn a_dry_run_of_init_writes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    support::write_file(home, "project/x", "");
    support::write_file(home, ".claude/CLAUDE.md", "# Mine\n");
    trs(home, &["init", "claude", "--global"]);
    support::write_file(home, ".claude/CLAUDE.md", "# Mine\n");
    std::fs::remove_file(home.join(".claude/trs.md")).unwrap();

    let out = trs(home, &["init", "--all", "--global", "--dry-run"]);
    assert!(out.status.success(), "{out:?}");
    let now = std::fs::read_to_string(home.join(".claude/CLAUDE.md")).unwrap();
    assert_eq!(now, "# Mine\n");
    assert!(!home.join(".claude/trs.md").exists());
}
