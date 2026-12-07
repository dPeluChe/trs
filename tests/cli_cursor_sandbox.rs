//! Cursor's agent sandbox blocked every history write, so its runs were
//! compressed but never logged. `trs init cursor --global` lets the sandbox
//! write the trs dir; uninstall takes it back out.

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
        .env_remove("CURSOR_SANDBOX")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn init_and_uninstall_manage_the_sandbox_write_path() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join(".cursor")).unwrap();
    let sandbox = h.join(".cursor/sandbox.json");
    let trs_dir = h.join(".trs").to_string_lossy().into_owned();

    trs(h, &["init", "cursor", "--global"]);
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sandbox).unwrap()).unwrap();
    assert_eq!(
        v["additionalReadwritePaths"],
        serde_json::json!([trs_dir.clone()])
    );
    assert!(trs(h, &["doctor"]).contains("agent sandbox can write the trs history"));

    trs(h, &["uninstall", "cursor", "--yes"]);
    assert!(!sandbox.exists(), "uninstall left trs in sandbox.json");
}
