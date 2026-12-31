//! Cursor's rules are `.mdc` files, so `trs audit-docs` has to read them.

use assert_cmd::Command;

#[test]
fn audit_docs_reads_cursor_mdc_rules() {
    let dir = tempfile::tempdir().unwrap();
    let rules = dir.path().join(".cursor/rules");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("style.mdc"),
        "---\nalwaysApply: true\n---\n\n# Style\n",
    )
    .unwrap();
    let out = Command::cargo_bin("trs")
        .unwrap()
        .arg("audit-docs")
        .arg(dir.path())
        .env("TRS_HOME", dir.path().join(".trs"))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("style.mdc"), "{text}");
}
