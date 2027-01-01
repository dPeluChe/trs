//! `trs is-clean` says the state once, on stdout, and the exit code carries it.

use assert_cmd::Command;

fn is_clean(dir: &std::path::Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("trs")
        .unwrap()
        .args(args)
        .arg("is-clean")
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
        .output()
        .unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn the_state_is_printed_once() {
    let base = tempfile::tempdir().unwrap();
    let (repo, outside) = (base.path().join("repo"), base.path().join("outside"));
    std::fs::create_dir(&outside).unwrap();
    std::process::Command::new("git")
        .args(["init", "-q"])
        .arg(&repo)
        .status()
        .unwrap();
    let none = String::new();

    assert_eq!(
        is_clean(&repo, &[]),
        (Some(0), "clean\n".into(), none.clone())
    );
    std::fs::write(repo.join("new.txt"), "x").unwrap();
    let dirty = "dirty (staged=0 unstaged=0 untracked=1 unmerged=0)\n";
    assert_eq!(is_clean(&repo, &[]), (Some(1), dirty.into(), none.clone()));
    assert_eq!(
        is_clean(&repo, &["--raw"]),
        (Some(1), "dirty\n".into(), none.clone())
    );
    for args in [&[][..], &["--raw"]] {
        assert_eq!(
            is_clean(&outside, args),
            (Some(2), "not a git repository\n".into(), none.clone())
        );
    }
}
