#![cfg(unix)]
//! `.githooks/pre-push` runs the whole suite, except on a push with nothing new
//! to check. Real pushes here, from a throwaway repo to a bare one, with a fake
//! `cargo` and a fake `gh` that write down how they were called.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

mod support;
use support::{fake_program, git, path_with, write_file};

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

/// `work/` with one commit already in `main` of `hub.git`, and the hook on.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let work = root.join("work");
    write_file(&work, "Cargo.toml", "[package]\n");
    write_file(&work, ".gitignore", "/target/\n");
    for file in [".githooks/pre-push", "scripts/with-target.sh"] {
        write_file(&work, file, "");
        fs::copy(file, work.join(file)).unwrap();
    }
    git(&root, &["init", "-q", "--bare", "hub.git"]);
    git(&work, &["init", "-q", "-b", "main"]);
    git(&work, &["add", "."]);
    git(&work, &["commit", "-q", "-m", "x"]);
    git(&work, &["remote", "add", "origin", "../hub.git"]);
    git(&work, &["push", "-q", "origin", "main"]);
    git(&work, &["config", "core.hooksPath", ".githooks"]);
    fs::create_dir(root.join("bin")).unwrap();
    fake_program(&root.join("bin/cargo"), "echo \"cargo $1\" >> \"$CALLS\"");
    fake_program(
        &root.join("bin/gh"),
        "echo \"gh $*\" >> \"$CALLS\"; echo \"$CI\"; [ -n \"$CI\" ]",
    );
    Fixture { _dir: dir, root }
}

const SUITE: [&str; 3] = ["cargo fmt", "cargo clippy", "cargo test"];

impl Fixture {
    /// The programs a push started, when the CI of main says `ci` ("" = no answer).
    fn push(&self, ci: &str, refs: &[&str]) -> Vec<String> {
        let log = self.root.join("calls.log");
        fs::write(&log, "").unwrap();
        let out = Command::new("git")
            .args(["push", "origin"])
            .args(refs)
            .current_dir(self.root.join("work"))
            .env("PATH", path_with(&self.root.join("bin")))
            .env("CALLS", &log)
            .env("CI", ci)
            // The machine's own hooks are not under test.
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env_remove("WITH_TARGET_ROOT")
            .env_remove("CARGO_TARGET_DIR")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "push {refs:?}: {said}");
        let calls = fs::read_to_string(&log).unwrap();
        calls.lines().map(String::from).collect()
    }

    fn work(&self, args: &[&str]) -> String {
        git(&self.root.join("work"), args).trim().to_string()
    }

    fn in_hub(&self, name: &str) -> bool {
        !git(&self.root.join("hub.git"), &["for-each-ref", name]).is_empty()
    }
}

#[test]
fn a_tag_on_a_commit_that_ci_passed_starts_no_suite() {
    let f = fixture();
    f.work(&["tag", "v1"]);
    f.work(&[
        "tag",
        "-a",
        "v2",
        "-m",
        "annotated: its sha is not the commit's",
    ]);
    let commit = f.work(&["rev-parse", "HEAD"]);
    for tag in ["v1", "v2"] {
        let calls = f.push("success", &[tag]);
        assert_eq!(calls.len(), 1, "{calls:?}");
        for part in ["../hub.git", "--branch main", "--event push", &commit] {
            assert!(calls[0].contains(part), "no {part} in {calls:?}");
        }
        assert!(f.in_hub(&format!("refs/tags/{tag}")));
    }
}

#[test]
fn any_other_answer_about_the_tag_runs_the_suite() {
    for ci in ["failure", "cancelled", "null", ""] {
        let f = fixture();
        f.work(&["tag", "v1"]);
        assert_eq!(f.push(ci, &["v1"])[1..], SUITE, "CI said {ci:?}");
    }
}

#[test]
fn a_branch_always_runs_the_suite_alone_or_beside_a_tag() {
    let f = fixture();
    f.work(&["branch", "b1"]);
    f.work(&["branch", "b2"]);
    f.work(&["tag", "v1"]);
    assert_eq!(f.push("success", &["b1"]), SUITE);
    let calls = f.push("success", &["v1", "b2"]);
    assert!(calls.ends_with(&SUITE.map(String::from)), "{calls:?}");
}

#[test]
fn deleting_a_ref_checks_nothing() {
    let f = fixture();
    f.work(&["tag", "v1"]);
    f.push("success", &["v1"]);
    assert!(f.push("", &[":refs/tags/v1"]).is_empty());
    assert!(!f.in_hub("refs/tags/v1"));
}

#[test]
fn called_by_hand_it_runs_the_suite() {
    let f = fixture();
    let log = f.root.join("calls.log");
    let out = Command::new(".githooks/pre-push")
        .current_dir(f.root.join("work"))
        .env("PATH", path_with(&f.root.join("bin")))
        .env("CALLS", &log)
        .env_remove("WITH_TARGET_ROOT")
        .env_remove("CARGO_TARGET_DIR")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success());
    let calls = fs::read_to_string(&log).unwrap();
    assert_eq!(calls.lines().collect::<Vec<_>>(), SUITE);
}
