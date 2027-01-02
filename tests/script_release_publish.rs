#![cfg(unix)]
//! What `release.yml` runs on a tag: `check-tag.sh` and `npm-publish.sh`, with a
//! throwaway repo and an `npm` that only writes down what it was asked.

use std::fs;
use std::process::{Command, Output};

use crate::support::{fake_program, git, path_with};

const BASE: &str = "@dpeluche/trs";
const PLATFORMS: usize = 5;

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `check-tag.sh` in a repo with version 9.9.9, one commit ahead of main or not.
fn check_tag(tag: &str, ahead: bool) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    fs::create_dir(repo.join("scripts")).unwrap();
    fs::copy("scripts/check-tag.sh", repo.join("scripts/check-tag.sh")).unwrap();
    fs::write(
        repo.join("Cargo.toml"),
        "[package]\nname = \"trs-cli\"\nversion = \"9.9.9\"\n\n[dependencies]\nx = { version = \"1.0.0\" }\n",
    )
    .unwrap();
    git(repo, &["init", "-q"]);
    git(repo, &["add", "."]);
    git(repo, &["commit", "-qm", "one"]);
    git(repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    if ahead {
        git(repo, &["commit", "-q", "--allow-empty", "-m", "two"]);
    }
    Command::new(repo.join("scripts/check-tag.sh"))
        .arg(tag)
        .current_dir(repo)
        .output()
        .unwrap()
}

#[test]
fn only_the_tag_of_the_version_in_cargo_toml_goes_on() {
    let good = check_tag("v9.9.9", false);
    assert!(good.status.success(), "{good:?}");
    for tag in [
        "v9.9.8",
        "9.9.9",
        "v9.9.9-rc.1",
        "v",
        "",
        "v9.9.9';process.exit(0)//",
    ] {
        let out = check_tag(tag, false);
        assert!(!out.status.success(), "{tag}: {out:?}");
        assert!(said(&out).contains("Cargo.toml says 9.9.9"), "{out:?}");
    }
}

#[test]
fn a_commit_that_is_not_in_main_is_not_released() {
    let out = check_tag("v9.9.9", true);
    assert!(!out.status.success(), "{out:?}");
    assert!(said(&out).contains("not in main"), "{out:?}");
}

/// An `npm` with its own registry, a folder. A package shows on the
/// `LATE`th time somebody asks after it was published, and `REFUSE` never goes in.
const NPM: &str = r#"key_of() { echo "$1" | tr '/@' '__'; }
case "$1" in
  view)
    key="$REGISTRY/$(key_of "$3")"
    [ -f "$key" ] || exit 1
    echo x >> "$key"
    [ "$(wc -l < "$key")" -ge "$LATE" ] && echo "9.9.9"
    exit 0 ;;
  publish)
    name=$(sed -n 's/^  "name": "\(.*\)",$/\1/p' package.json)
    echo "$name" >> "$REGISTRY/log"
    [ "$name" = "$REFUSE" ] && exit 1
    : > "$REGISTRY/$(key_of "$name@9.9.9")" ;;
esac
"#;

struct Npm {
    dir: tempfile::TempDir,
}

impl Npm {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("bin")).unwrap();
        fs::create_dir(dir.path().join("registry")).unwrap();
        fake_program(&dir.path().join("bin/npm"), NPM);
        Npm { dir }
    }

    fn publish(&self, late: &str, refuse: &str) -> Output {
        Command::new("scripts/npm-publish.sh")
            .arg("9.9.9")
            .env("PATH", path_with(&self.dir.path().join("bin")))
            .env("REGISTRY", self.dir.path().join("registry"))
            .env("LATE", late)
            .env("REFUSE", refuse)
            .env("NPM_PAUSE", "0")
            .output()
            .unwrap()
    }

    /// The names it was asked to publish, in order.
    fn asked(&self) -> Vec<String> {
        let log = fs::read_to_string(self.dir.path().join("registry/log")).unwrap_or_default();
        log.lines().map(str::to_string).collect()
    }
}

#[test]
fn the_base_package_goes_last_and_a_second_run_publishes_nothing() {
    let npm = Npm::new();
    let out = npm.publish("4", "");
    assert!(out.status.success(), "{out:?}");
    let asked = npm.asked();
    assert_eq!(asked.len(), PLATFORMS + 1, "{asked:?}");
    assert_eq!(asked.last().unwrap(), BASE);

    let again = npm.publish("1", "");
    assert!(again.status.success(), "{again:?}");
    assert_eq!(npm.asked().len(), PLATFORMS + 1);
    assert!(said(&again).contains("@dpeluche/trs@9.9.9 is already published"));
}

#[test]
fn the_base_package_waits_for_a_platform_that_npm_does_not_serve() {
    let npm = Npm::new();
    let out = npm.publish("1000", "");
    assert!(!out.status.success(), "{out:?}");
    assert!(said(&out).contains("run this job again"), "{out:?}");
    assert_eq!(npm.asked().len(), PLATFORMS);
}

#[test]
fn a_platform_that_fails_does_not_stop_the_others_and_stops_the_base() {
    let npm = Npm::new();
    let refused = "@dpeluche/trs-cli-linux-x64";
    let out = npm.publish("1", refused);
    assert!(!out.status.success(), "{out:?}");
    assert!(
        said(&out).contains(&format!("did not publish: {refused}")),
        "{out:?}"
    );
    let asked = npm.asked();
    assert_eq!(asked.len(), PLATFORMS, "{asked:?}");
    assert!(!asked.contains(&BASE.to_string()));
}
