//! `trs uninstall` must never take the user's own rules with it.

use crate::support;

use assert_cmd::Command;
use std::path::Path;
use std::process::Output;

fn run(cwd: &Path, args: &[&str]) -> Output {
    support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
        .args(args)
        .current_dir(cwd)
        .env("HOME", cwd)
        .env("USERPROFILE", cwd)
        .env("TRS_HOME", cwd.join(".trs"))
        .output()
        .unwrap()
}

fn trs(cwd: &Path, args: &[&str]) -> String {
    let out = run(cwd, args);
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}

const RULES: &str = "# trs (Token-Reducing Shell): terminal output optimization\n\nold text\n\n\
                     Reference: https://github.com/dPeluChe/trs\n";

#[test]
fn uninstall_leaves_the_users_rules_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(".windsurfrules");
    let read = || std::fs::read_to_string(&file).unwrap();
    let uninstall = || trs(dir.path(), &["uninstall", "windsurf", "--yes"]);

    std::fs::write(&file, format!("# Mine\n\nKeep.\n\n{RULES}\n## Also mine\n")).unwrap();
    let dry = trs(dir.path(), &["uninstall", "windsurf", "--yes", "--dry-run"]);
    assert!(dry.contains("would remove trs rules from"), "{dry}");
    assert!(read().contains("old text"));
    uninstall();
    assert_eq!(read(), "# Mine\n\nKeep.\n\n## Also mine\n");

    // The end of the trs part is missing: the file stays, and trs says so.
    let unclear = "# Mine\n\n# trs (Token-Reducing Shell)\nold text\n";
    std::fs::write(&file, unclear).unwrap();
    let said = uninstall();
    assert!(said.contains("remove them by hand"), "{said}");
    assert_eq!(read(), unclear);

    std::fs::write(&file, RULES).unwrap();
    uninstall();
    assert!(!file.exists());
}

#[test]
fn init_refreshes_a_rules_file_written_by_an_older_trs() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(".devin/rules/trs.md");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("---\ntrigger: always_on\n---\n\n{RULES}")).unwrap();
    trs(dir.path(), &["init", "devin"]);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("old text"), "{text}");
    assert!(text.starts_with("---\ntrigger: always_on"), "{text}");
    let again = trs(dir.path(), &["init", "devin"]);
    assert!(again.contains("already configured"), "{again}");
}

#[test]
fn uninstall_takes_the_output_saver_from_every_agent_that_has_it() {
    let homes = [
        ".claude",
        ".gemini",
        ".cursor",
        ".codex",
        ".codeium/windsurf/memories",
        ".factory",
        ".config/opencode",
        ".config/kilo",
        ".copilot",
        ".grok",
        ".kiro",
        ".openclaw/workspace",
    ];
    for args in [["uninstall", "--output-saver"], ["uninstall", "--all"]] {
        let dir = tempfile::tempdir().unwrap();
        for home in homes {
            std::fs::create_dir_all(dir.path().join(home)).unwrap();
        }
        let mine = dir.path().join(".factory/AGENTS.md");
        std::fs::write(&mine, "# Mine\n").unwrap();
        let installed = trs(dir.path(), &["output-saver", "--install"]);
        assert!(installed.contains("14 installed"), "{installed}");

        let dry = trs(dir.path(), &[args[0], args[1], "--dry-run"]);
        assert!(dry.contains("(kiro)") && dry.contains("(droid)"), "{dry}");

        let said = trs(dir.path(), &[args[0], args[1], "--yes"]);
        assert!(!said.contains('!'), "{said}");
        let left = trs(dir.path(), &["output-saver", "--refresh"]);
        assert!(left.contains("0 refreshed"), "{args:?}: {left}");
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "# Mine\n");
    }
}

/// It took the block from every agent, whichever one was named.
#[test]
fn the_output_saver_of_one_agent_leaves_the_others() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let has_block = |file: &str| {
        let text = std::fs::read_to_string(home.join(file)).unwrap_or_default();
        text.contains("Output saver")
    };
    let installed = || (has_block(".claude/trs.md"), has_block(".codex/AGENTS.md"));
    for dir in [".claude", ".codex"] {
        std::fs::create_dir(home.join(dir)).unwrap();
    }
    for agent in ["claude", "codex"] {
        trs(home, &["output-saver", agent, "--install"]);
    }
    assert_eq!(installed(), (true, true));

    let uninstall = |agent| trs(home, &["uninstall", agent, "--output-saver", "--yes"]);
    assert!(uninstall("bogus").contains("Unknown agent: 'bogus'"));
    assert!(uninstall("kiro").contains("no output-saver to remove"));
    assert!(uninstall("zed").contains("no output-saver of its own"));
    assert_eq!(installed(), (true, true));

    uninstall("codex");
    assert_eq!(installed(), (true, false));
    trs(home, &["uninstall", "--output-saver", "--yes"]);
    assert_eq!(installed(), (false, false));
}

/// They said `!` and ended with 0, so a script and `trs upgrade` saw success.
#[cfg(unix)]
#[test]
fn what_could_not_be_written_or_removed_is_exit_1() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let codex = home.join(".codex");
    std::fs::create_dir(&codex).unwrap();
    trs(home, &["output-saver", "codex", "--install"]);
    let block = codex.join("AGENTS.md");
    let stale = std::fs::read_to_string(&block).unwrap();
    std::fs::write(&block, stale.replace("Keep things simple", "old")).unwrap();

    let set_mode = |mode| {
        std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o555);
    let root = std::fs::write(codex.join("probe"), "").is_ok();
    let runs = [
        &["output-saver", "codex", "--install"][..],
        &["output-saver", "codex", "--refresh"],
        &["output-saver", "codex", "--remove"],
        &["uninstall", "codex", "--output-saver", "--yes"],
        &["uninstall", "codex", "--yes"],
        &["uninstall", "--all", "--yes"],
    ]
    .map(|args| (args, run(home, args)));
    set_mode(0o755);
    if root {
        return;
    }
    for (args, out) in runs {
        let said = format!("{args:?}: {out:?}");
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(!said.contains("trs removed from"), "{said}");
    }
    let out = run(home, &["uninstall", "--all", "--yes"]);
    assert!(out.status.success() && !out.stdout.is_empty(), "{out:?}");
}
