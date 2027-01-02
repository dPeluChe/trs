//! `docs/install.sh` and `docs/install.ps1`: a binary that was not verified
//! never reaches the install folder. The real scripts run here, the one of this
//! system, with a stand-in for the download that serves files from a folder.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use crate::support::write_file;

const ASSETS: [&str; 5] = [
    "trs-darwin-arm64",
    "trs-darwin-x64",
    "trs-linux-arm64",
    "trs-linux-x64",
    "trs-windows-x64.exe",
];
const BINARY: &str = "#!/bin/sh\necho trs 9.9.9\n";
const BINARY_SHA256: &str = "28021e5d46cfc30300c03ad279b570f148ed1062b9ed53c87cd97813fd02fab4";
const OLD: &str = "the trs that was there";
const NAME: &str = if cfg!(windows) { "trs.exe" } else { "trs" };

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

/// A release with every binary, and the SHA256SUMS `sums` makes of each name.
fn release(sums: impl Fn(&str) -> String) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for asset in ASSETS {
        write_file(&root, &format!("release/{asset}"), BINARY);
    }
    let lines: String = ASSETS.iter().map(|asset| sums(asset)).collect();
    write_file(&root, "release/SHA256SUMS", &lines);
    write_file(&root, &format!("bin/{NAME}"), OLD);
    fs::create_dir(root.join("tmp")).unwrap();
    Fixture { _dir: dir, root }
}

fn good_sum(asset: &str) -> String {
    format!("{BINARY_SHA256}  {asset}\n")
}

/// The script through its documented command, and exit code 3 when it fails:
/// an `exit` in it would close the window of whoever ran it.
#[cfg(windows)]
fn installer() -> Command {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"]);
    c.arg(
        "function Invoke-WebRequest { param($Uri, $OutFile, [switch]$UseBasicParsing)
             Add-Content \"$env:RELEASE/../asked\" $Uri
             Copy-Item \"$env:RELEASE/$(($Uri -split '/')[-1])\" $OutFile }
         try { Get-Content -Raw docs/install.ps1 | Invoke-Expression }
         catch { Write-Output \"FAILED: $_\"; exit 3 }",
    );
    c
}

#[cfg(unix)]
fn installer() -> Command {
    let mut c = Command::new("sh");
    c.arg("docs/install.sh");
    c
}

impl Fixture {
    fn install(&self, version: &str) -> Output {
        #[cfg(unix)]
        {
            fs::create_dir_all(self.root.join("fake")).unwrap();
            crate::support::fake_program(
                &self.root.join("fake/curl"),
                "while [ $# -gt 0 ]; do
                     case \"$1\" in -o) out=$2; shift ;; https:*) url=$1 ;; esac
                     shift
                 done
                 echo \"$url\" >> \"$RELEASE/../asked\"
                 cp \"$RELEASE/${url##*/}\" \"$out\" || exit 22",
            );
        }
        installer()
            .env("PATH", crate::support::path_with(&self.root.join("fake")))
            .env("RELEASE", self.root.join("release"))
            .env("TRS_VERSION", version)
            .env("TRS_INSTALL_DIR", self.root.join("bin"))
            .env("TRS_NO_MODIFY_PATH", "1")
            .env("HOME", &self.root)
            .env("TMPDIR", self.root.join("tmp"))
            .env("TEMP", self.root.join("tmp"))
            .env("TMP", self.root.join("tmp"))
            .output()
            .unwrap()
    }

    fn installed(&self) -> String {
        fs::read_to_string(self.root.join("bin").join(NAME)).unwrap()
    }

    fn asked(&self) -> String {
        fs::read_to_string(self.root.join("asked")).unwrap()
    }

    /// It said no with this reason, and left everything as it was.
    fn assert_refused(&self, out: &Output, reason: &str) {
        let text = said(out);
        let code = if cfg!(windows) { 3 } else { 1 };
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(reason), "no {reason:?} in {text}");
        assert_eq!(self.installed(), OLD);
        assert_eq!(fs::read_dir(self.root.join("bin")).unwrap().count(), 1);
        self.assert_no_leftovers();
    }

    fn assert_no_leftovers(&self) {
        let left: Vec<_> = fs::read_dir(self.root.join("tmp")).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
    }
}

fn said(out: &Output) -> String {
    let text = [&out.stdout[..], &out.stderr[..]].concat();
    String::from_utf8_lossy(&text).into_owned()
}

#[test]
fn a_binary_that_matches_its_sum_replaces_the_old_one() {
    let f = release(good_sum);
    let out = f.install("v0.14.3");
    assert!(out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("sha256 verified"), "{}", said(&out));
    assert_eq!(f.installed(), BINARY);
    f.assert_no_leftovers();
}

#[test]
fn without_the_sums_file_nothing_is_installed() {
    for version in ["v0.6.3", "v0.10.0", "v0.14.3", "v1.0.0"] {
        let f = release(good_sum);
        fs::remove_file(f.root.join("release/SHA256SUMS")).unwrap();
        f.assert_refused(&f.install(version), "cannot be verified");
        assert!(f.asked().contains(&format!("{version}/SHA256SUMS")));
    }
}

#[test]
fn a_sums_file_without_this_binary_installs_nothing() {
    let empty = release(|_| String::new());
    empty.assert_refused(&empty.install("v0.14.3"), "has no entry for trs-");
    let page = release(|_| "<html>Sign in to this network</html>\n".into());
    page.assert_refused(&page.install("v0.14.3"), "has no entry for trs-");
}

#[test]
fn another_sum_installs_nothing() {
    let f = release(|asset| format!("{}  {asset}\n", "0".repeat(64)));
    f.assert_refused(&f.install("v0.14.3"), "checksum mismatch");
}

#[test]
fn a_release_older_than_the_sums_installs_with_a_warning() {
    for version in ["v0.5.11", "v0.6.2"] {
        let f = release(good_sum);
        let out = f.install(version);
        assert!(out.status.success(), "{}", said(&out));
        assert!(said(&out).contains("unverified"), "{}", said(&out));
        assert!(!f.asked().contains("SHA256SUMS"));
        assert_eq!(f.installed(), BINARY);
    }
}

#[cfg(windows)]
#[test]
fn a_trs_in_use_stays_whole() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = release(good_sum);
    let target = f.root.join("bin").join(NAME);
    let in_use = fs::OpenOptions::new().read(true).share_mode(0).open(target);
    let out = f.install("v0.14.3");
    drop(in_use.unwrap());
    f.assert_refused(&out, "close the programs that use trs");
}

#[test]
fn the_windows_installer_is_plain_ascii() {
    let script = fs::read_to_string("docs/install.ps1").unwrap();
    let odd: Vec<char> = script.chars().filter(|c| !c.is_ascii()).collect();
    assert!(odd.is_empty(), "{odd:?}: see its first functions");
}
