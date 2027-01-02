//! `trs ingest`: a digest that missed something must not read as complete, and
//! what is not content stays silent.

use assert_cmd::Command;
use std::process::Output;

use crate::support;

/// The run and the digest it wrote. `-o` keeps it out of the shared store.
fn ingest(root: &std::path::Path) -> (Output, String) {
    let out = tempfile::tempdir().unwrap();
    let digest = out.path().join("digest.md");
    let run = Command::cargo_bin("trs")
        .unwrap()
        .args(["ingest", "-o"])
        .arg(&digest)
        .arg(root)
        .output()
        .unwrap();
    (run, std::fs::read_to_string(&digest).unwrap_or_default())
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    support::write_file(dir.path(), "ok.rs", "fn main() { println!(\"kept\"); }\n");
    dir
}

#[cfg(unix)]
#[test]
fn a_directory_it_could_not_read_fails_and_keeps_stdout_clean() {
    let dir = project();
    support::write_file(dir.path(), "locked/hidden.rs", "fn hidden() {}\n");
    let locked = dir.path().join("locked");
    let Some((out, digest)) = support::while_locked(&locked, || ingest(dir.path())) else {
        return;
    };

    assert_eq!(out.status.code(), Some(2));
    assert!(digest.contains("kept"), "{digest}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("failed: "), "{stdout}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("failed: ") && stderr.contains("locked"),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn a_file_it_could_not_read_fails() {
    let dir = project();
    support::write_file(dir.path(), "locked.rs", "fn hidden() {}\n");
    let locked = dir.path().join("locked.rs");
    let Some((out, digest)) = support::while_locked(&locked, || ingest(dir.path())) else {
        return;
    };
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("failed: locked.rs"));
    assert!(digest.contains("incomplete: 1 paths"), "{digest}");
}

#[cfg(unix)]
#[test]
fn a_locked_directory_it_skips_anyway_is_no_failure() {
    let dir = project();
    support::write_file(dir.path(), "node_modules/dep/index.js", "x\n");
    let locked = dir.path().join("node_modules/dep");
    let Some((out, _)) = support::while_locked(&locked, || ingest(dir.path())) else {
        return;
    };
    assert_eq!(out.status.code(), Some(0));
}

#[cfg(unix)]
fn committed_project() -> tempfile::TempDir {
    let dir = project();
    support::write_file(dir.path(), "locked/hidden.rs", "fn hidden() {}\n");
    support::write_file(dir.path(), ".gitignore", ".trs-home\n");
    support::git(dir.path(), &["init", "-q"]);
    support::git(dir.path(), &["add", "."]);
    support::git(dir.path(), &["commit", "-qm", "x"]);
    dir
}

#[cfg(unix)]
fn ingest_in_store(dir: &std::path::Path, args: &[&str]) -> Output {
    Command::cargo_bin("trs")
        .unwrap()
        .current_dir(dir)
        .env("TRS_HOME", dir.join(".trs-home"))
        .args(["ingest", "."])
        .args(args)
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn what_was_excluded_or_unchanged_is_no_failure() {
    let dir = committed_project();
    let run = |args: &[&str]| ingest_in_store(dir.path(), args);
    let Some(excluded) =
        support::while_locked(&dir.path().join("locked"), || run(&["--exclude", "locked"]))
    else {
        return;
    };
    assert_eq!(excluded.status.code(), Some(0), "{excluded:?}");

    // Untracked, so `git diff` leaves it out. A tracked one reads as modified once locked.
    support::write_file(
        dir.path(),
        "new.rs",
        "fn new() {}
",
    );
    let unchanged = dir.path().join("new.rs");
    let Some(unchanged) = support::while_locked(&unchanged, || run(&["--since", "HEAD"])) else {
        return;
    };
    assert_eq!(unchanged.status.code(), Some(0), "{unchanged:?}");
}

#[cfg(unix)]
#[test]
fn fresh_does_not_reuse_a_partial_digest() {
    let dir = committed_project();
    let run = || ingest_in_store(dir.path(), &["--fresh"]);
    let locked = dir.path().join("locked");
    let Some([first, second]) = support::while_locked(&locked, || [run(), run()]) else {
        return;
    };
    assert_eq!(first.status.code(), Some(2), "{first:?}");
    assert_eq!(second.status.code(), Some(2), "{second:?}");
}

#[cfg(unix)]
#[test]
fn binary_files_and_dangling_links_are_no_failure() {
    let dir = project();
    std::fs::write(dir.path().join("blob.rs"), [0xff, 0xfe, 0x00, 0x80]).unwrap();
    std::os::unix::fs::symlink("gone", dir.path().join("dangling.rs")).unwrap();
    std::os::unix::fs::symlink(".", dir.path().join("loop.rs")).unwrap();

    let (out, digest) = ingest(dir.path());
    assert_eq!(out.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("failed: "));
    assert!(digest.contains("kept"), "{digest}");
}

#[test]
fn a_root_inside_a_skipped_directory_is_still_read() {
    let parent = tempfile::tempdir().unwrap();
    support::write_file(
        parent.path(),
        "vendor/lib/ok.rs",
        "fn main() { let kept = 1; }\n",
    );
    let (out, digest) = ingest(&parent.path().join("vendor/lib"));
    assert_eq!(out.status.code(), Some(0));
    assert!(digest.contains("kept"), "{digest}");
}

#[test]
fn reading_a_digest_that_is_not_there_fails() {
    let home = tempfile::tempdir().unwrap();
    support::write_file(home.path(), "ingest/me/alpha-one.md", "digest one\n");
    support::write_file(home.path(), "ingest/me/alpha-two.md", "digest two\n");
    let read = |args: &[&str]| {
        Command::cargo_bin("trs")
            .unwrap()
            .env("TRS_HOME", home.path())
            .args(args)
            .output()
            .unwrap()
    };

    let found = read(&["ingest", "--read", "alpha-one"]);
    assert_eq!(found.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&found.stdout), "digest one\n");

    for (name, says) in [("nope", "No digest found"), ("alpha", "Multiple matches")] {
        let out = read(&["ingest", "--read", name]);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains(says));

        let out = read(&["--json", "ingest", "--read", name]);
        assert_eq!(out.status.code(), Some(1));
        assert!(support::document(&out).to_string().contains(says));
    }
}

#[test]
fn a_digest_is_read_only_for_the_project_that_was_named() {
    let home = tempfile::tempdir().unwrap();
    for (file, text) in [
        ("me/trs", "mine\n"),
        ("them/trs", "theirs\n"),
        ("me/spark", "spark\n"),
        ("me/spark-web", "web\n"),
    ] {
        support::write_file(home.path(), &format!("ingest/{file}.md"), text);
    }
    let read = |name: &str| {
        let out = Command::cargo_bin("trs")
            .unwrap()
            .env("TRS_HOME", home.path())
            .args(["ingest", "--read", name])
            .output()
            .unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).to_string();
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    };

    assert_eq!(read("me/trs").1, "mine\n");
    assert_eq!(read("them/trs").1, "theirs\n");
    assert_eq!(read("spark").1, "spark\n", "an exact name is not ambiguous");
    assert_eq!(read("k-web").1, "web\n", "part of a saved name still works");

    let (code, out, err) = read("trs-website");
    assert_eq!((code, out.as_str()), (Some(1), ""), "{err}");

    let (code, _, err) = read("trs");
    assert_eq!(code, Some(1));
    assert!(err.contains("--read me/trs") && err.contains("--read them/trs"));
}

#[test]
fn a_digest_replaces_only_its_own_project() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let ingest = |project: &str| {
        let root = work.path().join(project);
        support::write_file(&root, "main.rs", "fn main() { let kept = 1; }\n");
        let done = Command::cargo_bin("trs")
            .unwrap()
            .env("TRS_HOME", home.path())
            .arg("ingest")
            .arg(&root)
            .output()
            .unwrap();
        assert!(done.status.success());
    };
    let saved = |name: &str| home.path().join("ingest").join(name).exists();

    ingest("me/app");
    ingest("them/app");
    assert!(saved("me/app.md") && saved("me/app.json"));
    assert!(saved("them/app.md"));

    // The same project under a new owner: the old copy goes, with its sidecar.
    let root = work.path().join("me/app");
    let git = |args: &[&str]| {
        let done = std::process::Command::new("git")
            .args(args)
            .current_dir(&root)
            .status();
        assert!(done.unwrap().success());
    };
    git(&["init", "-q"]);
    git(&["remote", "add", "origin", "https://github.com/acme/app.git"]);
    ingest("me/app");
    assert!(saved("acme/app.md"));
    assert!(!saved("me/app.md") && !saved("me/app.json"));
    assert!(saved("them/app.md"));
}
