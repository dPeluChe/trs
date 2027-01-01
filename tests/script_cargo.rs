#![cfg(unix)]
//! `scripts/cargo.sh` links one `target/` into every worktree and decides when
//! the sources count as new, so it runs here in a throwaway repo with a fake
//! `cargo` that writes down how it was called.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};

mod support;
use support::{fake_program, git, path_with, write_file};

/// `main/` and its linked worktree `wt/`, both with the script.
struct Fixture {
    _root: tempfile::TempDir,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let main = root.join("main");
    write_file(&main, "Cargo.toml", "[package]\n");
    write_file(&main, "src/lib.rs", "");
    write_file(&main, "tests/it.rs", "");
    write_file(&main, ".gitignore", "/target\n");
    fs::create_dir_all(main.join("scripts")).unwrap();
    fs::copy("scripts/cargo.sh", main.join("scripts/cargo.sh")).unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["add", "."]);
    git(&main, &["commit", "-q", "-m", "x"]);
    git(&main, &["worktree", "add", "-q", "../wt"]);
    fs::create_dir(root.join("bin")).unwrap();
    fake_program(
        &root.join("bin/cargo"),
        "echo \"start $(basename \"$PWD\") jobs=$CARGO_BUILD_JOBS $*\" >> \"$CALLS\"\n\
         sleep \"${FAKE_SLEEP:-0}\"; echo end >> \"$CALLS\"; exit \"${FAKE_EXIT:-0}\"",
    );
    Fixture { _root: dir, root }
}

impl Fixture {
    fn command(&self, checkout: &str, args: &[&str]) -> Command {
        let mut c = Command::new(self.root.join(checkout).join("scripts/cargo.sh"));
        c.args(args)
            .current_dir(&self.root)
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
        self.command(checkout, args).output().unwrap()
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
        let renewed = |f: &PathBuf| fs::metadata(f).unwrap().modified().unwrap() > old;
        let count = files.iter().filter(|f| renewed(f)).count();
        assert!(count == 0 || count == files.len(), "only {count} renewed");
        count > 0
    }
}

#[test]
fn a_worktree_builds_in_the_target_of_the_main_checkout() {
    let f = fixture();
    assert!(f.run("wt", &["test", "--test", "it"]).status.success());
    assert!(f.run("main", &["build"]).status.success());
    assert_eq!(
        f.calls(),
        [
            "start wt jobs=4 test --test it",
            "end",
            "start main jobs= build",
            "end"
        ]
    );
    let (main, wt) = (f.root.join("main"), f.root.join("wt"));
    assert_eq!(
        fs::read_link(wt.join("target")).unwrap(),
        main.join("target")
    );
    assert!(!main.join("target").is_symlink());
    assert_eq!(git(&wt, &["status", "--short"]), "");

    fs::write(main.join("target/built"), "x").unwrap();
    git(&main, &["worktree", "remove", "../wt"]);
    assert!(!wt.exists());
    assert!(main.join("target/built").exists(), "it went with the link");
}

#[test]
fn the_sources_count_as_new_only_after_a_run_in_another_worktree() {
    let f = fixture();
    f.run("wt", &["build"]);
    let renewed = age(&f.root.join("wt"));
    f.run("wt", &["build"]);
    assert!(!renewed(), "nobody else built: cargo's own dates are right");
    f.run("main", &["build"]);
    f.run("wt", &["build"]);
    assert!(renewed(), "main built last: what is there may be from main");
}

#[test]
fn two_runs_take_turns_and_the_second_says_what_it_waits_for() {
    let f = fixture();
    // No lock tool on this machine: the script runs cargo without one.
    let has = |tool: &str| {
        std::env::split_paths(&std::env::var_os("PATH").unwrap()).any(|d| d.join(tool).exists())
    };
    if !has("lockf") && !has("flock") {
        return;
    }
    let first = f
        .command("wt", &["test"])
        .env("FAKE_SLEEP", "2")
        .spawn()
        .unwrap();
    while f.calls().is_empty() {
        std::thread::sleep(Duration::from_millis(20));
    }
    let second = f.run("main", &["build"]);
    assert!(first.wait_with_output().unwrap().status.success());
    let order: Vec<String> = f
        .calls()
        .iter()
        .map(|l| l.split(' ').take(2).collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(order, ["start wt", "end", "start main", "end"]);
    let said = String::from_utf8_lossy(&second.stderr).into_owned();
    assert!(
        said.contains(&format!(
            "waiting for the run in {}",
            f.root.join("wt").display()
        )),
        "{said}"
    );
}

#[test]
fn the_exit_code_and_the_limits_of_the_caller_go_through() {
    let f = fixture();
    let out = f
        .command("wt", &["test"])
        .env("FAKE_EXIT", "101")
        .env("CARGO_BUILD_JOBS", "2")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(101));
    assert_eq!(f.calls()[0], "start wt jobs=2 test");
}

#[test]
fn a_worktree_with_its_own_target_keeps_it() {
    let f = fixture();
    write_file(&f.root, "wt/target/mine", "x");
    let out = f.run("wt", &["build"]);
    assert!(out.status.success());
    assert!(f.root.join("wt/target/mine").exists());
    assert!(!f.root.join("wt/target").is_symlink());
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(said.contains("a folder of its own"), "{said}");
}
