//! `trs ingest`: a value it cannot use is an error, never a bigger digest or
//! "no files found".

use assert_cmd::Command;
use std::path::Path;

mod support;

/// The project in `proj`, beside the digest store.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    support::write_file(&root, "src/a.rs", "pub fn a() {}\n");
    support::git(&root, &["init", "-q"]);
    commit(&root);
    dir
}

fn commit(root: &Path) {
    support::git(root, &["add", "src"]);
    support::git(root, &["commit", "-qm", "change"]);
}

fn ingest(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("trs")
        .unwrap()
        .current_dir(dir.join("proj"))
        .env("TRS_HOME", dir.join("home"))
        .args(["ingest", "--print"])
        .args(args)
        .output()
        .unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn a_value_it_cannot_use_is_an_error() {
    let dir = project();
    for (args, code, says) in [
        (&["-l", "bogus"][..], 2, "bogus"),
        (&["-b", "xyz"], 2, "number of tokens"),
        (&["--warn-at", "lots"], 2, "number of tokens"),
        (&["--since", "nosuchref"], 1, "nosuchref"),
    ] {
        let (status, stdout, stderr) = ingest(dir.path(), args);
        assert_eq!(status, Some(code), "{args:?}: {stderr}");
        assert!(stderr.contains(says), "{args:?}: {stderr}");
        assert_eq!(stdout, "", "{args:?}");
    }
}

#[test]
fn a_folder_without_git_has_no_list_of_changes() {
    let dir = tempfile::tempdir().unwrap();
    support::write_file(dir.path(), "proj/a.rs", "pub fn a() {}\n");
    let (status, _, stderr) = ingest(dir.path(), &["--changed"]);
    assert_eq!(status, Some(1), "{stderr}");
    assert!(stderr.contains("not a git repository"), "{stderr}");
}

#[test]
fn the_values_it_knows_still_work() {
    let dir = project();
    for args in [
        &["-l", "full"][..],
        &["-l", "agg"],
        &["-b", "128k"],
        &["-b", "64000"],
        &["--warn-at", "0"],
    ] {
        let (status, stdout, stderr) = ingest(dir.path(), args);
        assert_eq!(status, Some(0), "{args:?}: {stderr}");
        assert!(stdout.contains("pub fn a()"), "{args:?}: {stdout}");
    }
    let root = dir.path().join("proj");
    support::write_file(&root, "src/b.rs", "pub fn b() {}\n");
    commit(&root);
    let (status, stdout, _) = ingest(dir.path(), &["--since", "HEAD~1"]);
    assert_eq!(status, Some(0));
    assert!(
        stdout.contains("pub fn b") && !stdout.contains("pub fn a"),
        "{stdout}"
    );
}

#[test]
fn a_stored_commit_that_is_gone_means_the_whole_project() {
    let dir = project();
    assert_eq!(ingest(dir.path(), &[]).0, Some(0));
    let root = dir.path().join("proj");
    std::fs::remove_dir_all(root.join(".git")).unwrap();
    support::git(&root, &["init", "-q"]);
    support::write_file(&root, "src/c.rs", "pub fn c() {}\n");
    commit(&root);
    let (status, stdout, stderr) = ingest(dir.path(), &["--since-last"]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(stderr.contains("is gone"), "{stderr}");
    assert!(
        stdout.contains("pub fn a") && stdout.contains("pub fn c"),
        "{stdout}"
    );
}

/// On Windows `src\gen` is the usual way to type a path.
#[test]
fn an_excluded_path_is_typed_as_the_system_writes_it() {
    let dir = project();
    support::write_file(&dir.path().join("proj"), "src/gen/b.rs", "pub fn b() {}\n");
    let typed = Path::new("src").join("gen").display().to_string();
    for pattern in [typed.as_str(), "src/gen"] {
        let (status, digest, stderr) = ingest(dir.path(), &["-e", pattern]);
        assert_eq!(status, Some(0), "{stderr}");
        assert!(digest.contains("a.rs"), "{pattern}: {digest}");
        assert!(!digest.contains("b.rs"), "{pattern}: {digest}");
    }
}

#[test]
fn a_digest_is_named_after_the_repo_and_not_after_its_folder() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let root = work.path().join("wt-fix");
    support::write_file(&root, "src/main.rs", "fn main() {}\n");
    let title = |folder: &std::path::Path, flag: &str| {
        let out = Command::cargo_bin("trs")
            .unwrap()
            .env("TRS_HOME", home.path())
            .arg("ingest")
            .arg(folder)
            .arg(flag)
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        text.lines().next().unwrap_or_default().to_string()
    };
    assert!(title(&root, "--print").starts_with("# wt-fix ("));

    support::git(&root, &["init", "-q"]);
    let origin = "https://github.com/acme/app.git";
    support::git(&root, &["remote", "add", "origin", origin]);
    assert!(title(&root, "--print").starts_with("# app ("));
    assert_eq!(title(&root, "--deps"), "# app: import graph");
}
