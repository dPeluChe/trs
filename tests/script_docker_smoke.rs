#![cfg(unix)]
//! `scripts/docker-smoke.sh` with a fake `docker`: it must try every distro and
//! count what happened, whatever the first one does.

use std::process::Command;

use crate::support;

/// Answers by image: a healthy trs, one with a failed check, a trs that cannot
/// start, and an image Docker cannot run.
const DOCKER: &str = r#"
[ "$1" = info ] && exit 0
doc() {
  echo "{\"checks\":[{\"name\":\"dep:git\",\"status\":\"$1\",\"detail\":\"git not found\"}],"
  echo "\"summary\":{\"total\":3,\"pass\":$2,\"fail\":$3,\"warn\":$4}}"
}
case "$*" in
  *ubuntu:22.04*) doc pass 3 0 0 ;;
  *ubuntu:24.04*) doc pass 2 0 1 ;;
  *debian*) doc fail 2 1 0; exit 1 ;;
  *alpine*) echo 'sh: trs: not found' >&2; exit 127 ;;
  *) echo 'docker: no matching manifest' >&2; exit 125 ;;
esac"#;

#[test]
fn every_distro_is_tried_and_counted() {
    let dir = tempfile::tempdir().unwrap();
    support::fake_program(&dir.path().join("docker"), DOCKER);
    support::write_file(dir.path(), "trs-linux", "");
    let run = |args: &[&str]| {
        let out = Command::new("bash")
            .arg("scripts/docker-smoke.sh")
            .args(args)
            .env("PATH", support::path_with(dir.path()))
            .env("TRS_BINARY", dir.path().join("trs-linux"))
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        (out.status.code(), text)
    };

    let (code, text) = run(&[]);
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("Summary: 2 passed, 2 failed, 2 skipped"),
        "{text}"
    );
    assert!(text.contains("! dep:git: git not found"), "{text}");
    assert!(
        text.contains("(exit 127): sh: trs: not found"),
        "a trs that does not start is a failure: {text}"
    );

    let (code, text) = run(&["ubuntu"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("Summary: 2 passed, 0 failed, 0 skipped"),
        "{text}"
    );
}
