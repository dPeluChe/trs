//! `trs report` and `trs debug-info` hold commands and their output: nobody else
//! on the machine reads the file, and what looks like a credential is masked.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use crate::support::write_file;

/// Apart from the rest, so secret scanners do not take the fixture for real.
const KEY: &str = "API_KEY";
const PEM: &str = "PRIVATE KEY";

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

/// A history where `cmd` is big enough to be in the coverage report.
fn runs_of(cmd: &str) -> String {
    let entry = serde_json::json!({
        "ts": 1767225600, "cmd": cmd, "in_bytes": 9000, "out_bytes": 9000,
        "saved_pct": 0, "ms": 5, "cwd": "/x",
    });
    format!("{entry}\n").repeat(30)
}

/// A `.trs` with one command and one saved output, both with secrets.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    write_file(
        &root,
        "trs/history.jsonl",
        &runs_of("deploy --password=OLDSECRET now"),
    );
    let long_key = "KEYSECRET\n".repeat(900);
    write_file(
        &root,
        "trs/tee/1_2_deploy.log",
        &format!(
            "deploy started\n{KEY}=ENVSECRET\n-----BEGIN {PEM}-----\n{long_key}\
             -----END {PEM}-----\n"
        ),
    );
    // Saved before the key was whole: what comes after it in the report stays.
    write_file(
        &root,
        "trs/tee/2_2_deploy.log",
        &format!("cut log\n-----BEGIN {PEM}-----\nKEYSECRET\n"),
    );
    fs::create_dir(root.join("tmp")).unwrap();
    Fixture { _dir: dir, root }
}

impl Fixture {
    fn trs(&self, args: &[&str]) -> Output {
        let out = assert_cmd::Command::cargo_bin("trs")
            .unwrap()
            .args(args)
            .env("TRS_HOME", self.root.join("trs"))
            .env("TMPDIR", self.root.join("tmp"))
            .env("TMP", self.root.join("tmp"))
            .env("TEMP", self.root.join("tmp"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        out
    }

    fn reports(&self) -> Vec<PathBuf> {
        let dir = fs::read_dir(self.root.join("tmp")).unwrap();
        dir.map(|entry| entry.unwrap().path()).collect()
    }
}

fn assert_no_secret(text: &str) {
    assert!(!text.contains("SECRET"), "{text}");
    assert!(text.contains("[REDACTED]"), "{text}");
}

#[cfg(unix)]
fn assert_private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{}", path.display());
}

#[cfg(not(unix))]
fn assert_private(_: &Path) {}

#[test]
fn debug_info_masks_the_saved_output_and_writes_a_private_file() {
    let f = fixture();
    let printed = f.trs(&["debug-info"]);
    let printed = String::from_utf8_lossy(&printed.stdout).into_owned();
    assert_no_secret(&printed);
    for kept in ["deploy started", "cut log", "=== end debug-info ==="] {
        assert!(printed.contains(kept), "no {kept:?} in {printed}");
    }

    let file = f.root.join("debug.txt");
    f.trs(&["debug-info", "-o", file.to_str().unwrap()]);
    assert_no_secret(&fs::read_to_string(&file).unwrap());
    assert_private(&file);
}

#[test]
fn each_report_is_a_new_private_file() {
    let f = fixture();
    f.trs(&["report", "bug"]);
    f.trs(&["report", "bug"]);
    f.trs(&["report", "coverage", "--days", "9999"]);
    let reports = f.reports();
    assert_eq!(reports.len(), 3, "{reports:?}");
    for report in reports {
        assert_no_secret(&fs::read_to_string(&report).unwrap());
        assert_private(&report);
    }
}

#[test]
fn the_coverage_report_keeps_valid_json_when_it_masks() {
    let f = fixture();
    let history = runs_of("deploy --header \"Authorization: Bearer OLDSECRET\" now");
    write_file(&f.root, "trs/history.jsonl", &history);
    f.trs(&["report", "coverage", "--days", "9999"]);
    let text = fs::read_to_string(&f.reports()[0]).unwrap();
    assert_no_secret(&text);
    let json = text.split("```json\n").nth(1).unwrap();
    let json = json.split("\n```").next().unwrap();
    serde_json::from_str::<serde_json::Value>(json).unwrap_or_else(|e| panic!("{e}: {json}"));
}

/// The name was always the same, so a link left there first was written through.
#[cfg(unix)]
#[test]
fn a_link_with_the_old_name_is_left_alone() {
    let f = fixture();
    let victim = f.root.join("victim.txt");
    fs::write(&victim, "ORIGINAL").unwrap();
    for name in ["trs-bug.md", "trs-coverage.md"] {
        std::os::unix::fs::symlink(&victim, f.root.join("tmp").join(name)).unwrap();
    }
    f.trs(&["report", "bug"]);
    f.trs(&["report", "coverage", "--days", "9999"]);
    assert_eq!(fs::read_to_string(&victim).unwrap(), "ORIGINAL");
}

/// Joined with spaces, only the first word of the password was masked.
#[test]
fn the_history_masks_a_password_of_several_words_whole() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&["git"][..], &["raw", "git"], &["err", "git"]] {
        assert_cmd::Command::cargo_bin("trs")
            .unwrap()
            .args(args)
            .args(["log", "--password", "first second", "-1"])
            .env("TRS_HOME", dir.path())
            .output()
            .unwrap();
        let history = fs::read_to_string(dir.path().join("history.jsonl")).unwrap();
        let last = history.lines().last().unwrap();
        assert!(
            last.contains("--password [REDACTED] -1"),
            "{args:?}: {last}"
        );
    }
}
