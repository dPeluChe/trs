#![cfg(unix)]
//! `scripts/with-target.sh` gives every worktree one `target/` and decides when
//! the sources count as new, so it runs here in a throwaway repo with a fake
//! `cargo` that writes down how it was called.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};

mod support;
use support::{fake_program, git, path_with, write_file};

/// `main/` and its linked worktree `wt/`, both with the script.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let main = root.join("main");
    write_file(&main, "Cargo.toml", "[package]\n");
    write_file(&main, "src/lib.rs", "");
    write_file(&main, "tests/it.rs", "");
    write_file(&main, ".gitignore", "/target/\n");
    fs::create_dir(main.join("scripts")).unwrap();
    fs::copy(
        "scripts/with-target.sh",
        main.join("scripts/with-target.sh"),
    )
    .unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["add", "."]);
    git(&main, &["commit", "-q", "-m", "x"]);
    git(&main, &["worktree", "add", "-q", "../wt"]);
    fs::create_dir(root.join("bin")).unwrap();
    fake_program(
        &root.join("bin/cargo"),
        "echo \"start $(basename \"$PWD\") jobs=$CARGO_BUILD_JOBS $*\" >> \"$CALLS\"\n\
         echo \"$CARGO_TARGET_DIR\" > \"$CALLS.target\"\n\
         while [ -n \"$FAKE_WAIT\" ] && [ ! -e \"$FAKE_WAIT\" ]; do sleep 0.05; done\n\
         echo end >> \"$CALLS\"; exit \"${FAKE_EXIT:-0}\"",
    );
    Fixture { _dir: dir, root }
}

impl Fixture {
    fn command(&self, checkout: &str, args: &[&str]) -> Command {
        let mut c = Command::new("scripts/with-target.sh");
        c.args(args)
            .current_dir(self.root.join(checkout))
            .env("PATH", path_with(&self.root.join("bin")))
            .env("CALLS", self.root.join("calls.log"))
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_JOBS")
            .env_remove("GIT_DIR")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }

    fn run(&self, checkout: &str, args: &[&str]) -> Output {
        let out = self.command(checkout, args).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{checkout} {args:?}: {said}");
        out
    }

    fn calls(&self) -> Vec<String> {
        let log = fs::read_to_string(self.root.join("calls.log")).unwrap_or_default();
        log.lines().map(String::from).collect()
    }
}

/// Makes the sources an hour old; the answer says whether a later run renewed them.
fn age(checkout: &Path) -> impl Fn() -> bool {
    let files = ["src/lib.rs", "tests/it.rs", "Cargo.toml"].map(|f| checkout.join(f));
    let old = SystemTime::now() - Duration::from_secs(3600);
    for file in &files {
        let file = fs::File::options().append(true).open(file).unwrap();
        file.set_modified(old).unwrap();
    }
    move || {
        let renewed = |f: &&PathBuf| {
            let age = fs::metadata(f).unwrap().modified().unwrap();
            age.duration_since(old).unwrap() > Duration::from_secs(60)
        };
        let count = files.iter().filter(renewed).count();
        assert!(count == 0 || count == files.len(), "only {count} renewed");
        count > 0
    }
}

#[test]
fn every_worktree_builds_in_the_target_of_the_main_checkout() {
    let f = fixture();
    let shared = f.root.join("main/target").display().to_string();
    for checkout in ["wt", "main"] {
        f.run(checkout, &["cargo", "test", "--test", "it"]);
        let used = fs::read_to_string(f.root.join("calls.log.target")).unwrap();
        assert_eq!(used.trim(), shared, "{checkout}");
    }
    assert_eq!(f.calls()[0], "start wt jobs=4 test --test it");
    assert_eq!(f.calls()[2], "start main jobs= test --test it");
    assert!(!f.root.join("wt/target").exists());
}

#[test]
fn the_sources_count_as_new_only_after_a_run_in_another_worktree() {
    let f = fixture();
    f.run("wt", &["cargo", "build"]);
    let renewed = age(&f.root.join("wt"));
    f.run("wt", &["cargo", "build"]);
    assert!(!renewed(), "nobody else built: cargo's own dates are right");
    f.run("main", &["cargo", "build"]);
    f.run("wt", &["cargo", "build"]);
    assert!(renewed(), "main built last: what is there may be from main");
}

#[test]
fn two_runs_take_turns_and_the_second_says_what_it_waits_for() {
    let f = fixture();
    let go = f.root.join("go");
    let mut first = f
        .command("wt", &["cargo", "test"])
        .env("FAKE_WAIT", &go)
        .spawn()
        .unwrap();
    while f.calls().is_empty() {
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut second = f.command("main", &["cargo", "build"]).spawn().unwrap();
    let says = format!(
        "with-target: waiting for the command in {}\n",
        f.root.join("wt").display()
    );
    let mut said = vec![0; says.len()];
    let stderr = second.stderr.as_mut().unwrap();
    stderr.read_exact(&mut said).unwrap();
    assert_eq!(String::from_utf8_lossy(&said), says);
    fs::write(&go, "").unwrap();
    assert!(first.wait().unwrap().success() && second.wait().unwrap().success());
    assert_eq!(
        f.calls(),
        [
            "start wt jobs=4 test",
            "end",
            "start main jobs= build",
            "end"
        ]
    );
}

/// The whole command holds the lock, and what it runs may call the script again.
#[test]
fn a_command_that_uses_the_script_again_does_not_wait_for_itself() {
    let f = fixture();
    let inside = "scripts/with-target.sh cargo build && cargo test";
    f.run("wt", &["sh", "-c", inside]);
    let calls = f.calls();
    assert_eq!(calls[0], "start wt jobs=4 build");
    assert_eq!(calls[2], "start wt jobs=4 test");
}

#[test]
fn the_exit_code_and_the_limits_of_the_caller_go_through() {
    let f = fixture();
    let out = f
        .command("wt", &["cargo", "test"])
        .env("FAKE_EXIT", "101")
        .env("CARGO_BUILD_JOBS", "2")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(101));
    assert_eq!(f.calls()[0], "start wt jobs=2 test");
    let usage = f.command("wt", &[]).output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&usage.stderr).contains("Usage:"));
}
