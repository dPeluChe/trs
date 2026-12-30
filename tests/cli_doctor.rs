mod support;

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
