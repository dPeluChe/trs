//! `trs tail --follow`: what it prints at the start, and that it stays open.

use assert_cmd::Command;
use predicates::prelude::*;
use std::io::{Read, Write};
use std::process::Stdio;
use std::time::{Duration, Instant};

fn log(lines: &[&str]) -> tempfile::NamedTempFile {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
    file
}

/// Follows `file` until the output has `expected`, then stops it. It waits for
/// the text and not for a fixed time, so a busy machine only makes it slower.
fn follow(flags: &[&str], file: &tempfile::NamedTempFile, expected: &str) -> String {
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("trs"))
        .arg("tail")
        .arg(file.path())
        .args(flags)
        .arg("-f")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut block = [0; 4096];
        while let Ok(n @ 1..) = stdout.read(&mut block) {
            if send.send(block[..n].to_vec()).is_err() {
                return;
            }
        }
    });
    let mut out = String::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !out.contains(expected) && Instant::now() < deadline {
        if let Ok(block) = receive.recv_timeout(Duration::from_millis(200)) {
            out.push_str(&String::from_utf8_lossy(&block));
        }
    }
    let ended = child.try_wait().unwrap();
    child.kill().ok();
    child.wait().unwrap();
    assert!(out.contains(expected), "no {expected:?} in {out:?}");
    assert!(ended.is_none(), "it stopped following: {ended:?}");
    out
}

#[test]
fn test_tail_follow_flag_in_help() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("tail")
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("--follow"))
        .stdout(predicate::str::contains("streaming mode"));
}

#[test]
fn test_tail_follow_shows_initial_output() {
    let file = log(&["initial line 1", "initial line 2"]);
    let out = follow(&[], &file, "initial line 2");
    assert!(out.contains("initial line 1"), "{out}");
}

#[test]
fn test_tail_follow_prints_a_line_added_later() {
    let file = log(&["first"]);
    let mut writer = file.reopen().unwrap();
    std::io::Seek::seek(&mut writer, std::io::SeekFrom::End(0)).unwrap();
    let late = std::thread::spawn(move || {
        // Long enough for trs to start; if it is late, the line is part of the
        // first output and the test still holds.
        std::thread::sleep(Duration::from_millis(500));
        writeln!(writer, "added later").unwrap();
    });
    follow(&[], &file, "added later");
    late.join().unwrap();
}

#[test]
fn test_tail_follow_in_every_format() {
    let file = log(&["INFO: fine", "ERROR: bad"]);
    for (flag, expected) in [
        ("--compact", "lines (of 2)"),
        ("--agent", "Lines: 2 of 2 total"),
        ("--csv", "2,ERROR: bad,true"),
        ("--json", "}\n"),
    ] {
        let out = follow(&[flag], &file, expected);
        assert!(out.contains("ERROR: bad"), "{flag}: {out}");
    }
}

#[test]
fn test_tail_follow_with_its_own_flags() {
    let file = log(&["INFO: starting", "ERROR: failed", "FATAL: crash"]);
    let errors = follow(&["--errors"], &file, "FATAL: crash");
    assert!(!errors.contains("INFO"), "{errors}");
    let last = follow(&["--lines", "1"], &file, "FATAL: crash");
    assert!(!last.contains("ERROR: failed"), "{last}");
}

#[test]
fn test_tail_follow_empty_file() {
    follow(&[], &log(&[]), "File is empty");
}
