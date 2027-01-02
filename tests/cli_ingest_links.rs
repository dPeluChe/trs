#![cfg(unix)]
//! `trs ingest` and symbolic links: a repo can ship one that points at a file
//! of whoever digests it, so a link never brings in content by itself.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Output;

use crate::support::{git, write_file};

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

/// `repo/` with one committed file, and a secret beside it.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    write_file(&root, "outside/key.txt", "OUTSIDE_SECRET\n");
    write_file(&root, "repo/real.md", "# Real title\n");
    git(&root.join("repo"), &["init", "-q"]);
    Fixture { _dir: dir, root }
}

impl Fixture {
    fn link(&self, target: impl AsRef<Path>, name: &str) {
        symlink(target, self.root.join("repo").join(name)).unwrap();
    }

    fn ingest(&self, args: &[&str]) -> Output {
        self.ingest_at("repo", args)
    }

    fn ingest_at(&self, folder: &str, args: &[&str]) -> Output {
        let out = assert_cmd::Command::cargo_bin("trs")
            .unwrap()
            .args(["ingest", "--print"])
            .args(args)
            .arg(self.root.join(folder))
            .env("TRS_HOME", self.root.join("trs"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        out
    }
}

fn digest(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_link_to_outside_the_project_is_named_on_stderr_and_not_read() {
    let f = fixture();
    write_file(&f.root, "repo/docs/a.md", "# A\n");
    f.link(f.root.join("outside/key.txt"), "absolute.md");
    f.link("../../outside/key.txt", "docs/relative.md");
    f.link("absolute.md", "README.md");
    for args in [&[][..], &["--changed"], &["-l", "aggressive"], &["--html"]] {
        let report = f.root.join("report.html");
        let mut args = args.to_vec();
        if args == ["--html"] {
            args.extend(["-o", report.to_str().unwrap()]);
        }
        let out = f.ingest(&args);
        let text = digest(&out) + &std::fs::read_to_string(&report).unwrap_or_default();
        for absent in ["OUTSIDE_SECRET", "absolute.md", "relative.md", "README.md"] {
            assert!(!text.contains(absent), "{args:?} has {absent}: {text}");
        }
        assert!(text.contains("real.md"), "{args:?}: {text}");
        let said = String::from_utf8_lossy(&out.stderr);
        for name in ["absolute.md", "docs/relative.md", "README.md"] {
            assert!(said.contains(name), "{args:?} does not say {name}: {said}");
        }
    }
}

#[test]
fn a_link_to_a_file_of_the_digest_is_one_more_name_for_it() {
    let f = fixture();
    f.link("real.md", "CLAUDE.md");
    let out = f.ingest(&[]);
    let text = digest(&out);
    assert!(text.contains("CLAUDE.md & real.md"), "{text}");
    assert_eq!(text.matches("Real title").count(), 1, "{text}");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("outside"));
}

#[test]
fn a_link_to_a_file_the_digest_leaves_out_does_not_bring_it_in() {
    let f = fixture();
    write_file(&f.root, "repo/.gitignore", "local.txt\n");
    write_file(&f.root, "repo/local.txt", "IGNORED_SECRET\n");
    write_file(&f.root, "repo/excluded/x.md", "EXCLUDED_TEXT\n");
    f.link("local.txt", "notes.md");
    f.link("excluded/x.md", "other.md");
    let text = digest(&f.ingest(&["--exclude", "excluded/"]));
    for absent in ["IGNORED_SECRET", "EXCLUDED_TEXT"] {
        assert!(!text.contains(absent), "{text}");
    }
    assert!(text.contains("Real title"), "{text}");
}

#[test]
fn a_project_reached_through_a_link_reads_the_same() {
    let f = fixture();
    f.link("real.md", "CLAUDE.md");
    symlink(f.root.join("repo"), f.root.join("way-in")).unwrap();
    let text = digest(&f.ingest_at("way-in", &[]));
    assert!(text.contains("CLAUDE.md & real.md"), "{text}");
}
