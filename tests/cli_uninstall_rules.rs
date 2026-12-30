//! `trs uninstall` must never take the user's own rules with it.

mod support;

use assert_cmd::Command;
use std::path::Path;

fn trs(cwd: &Path, args: &[&str]) -> String {
    let out = support::clear_agent_homes(&mut Command::cargo_bin("trs").unwrap())
        .args(args)
        .current_dir(cwd)
        .env("HOME", cwd)
        .env("USERPROFILE", cwd)
        .env("TRS_HOME", cwd.join(".trs"))
        .output()
        .unwrap();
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
