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
    follow_with("--follow", flags, file, expected)
}

fn follow_with(
    follow: &str,
    flags: &[&str],
    file: &tempfile::NamedTempFile,
    expected: &str,
) -> String {
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("trs"))
        .arg("tail")
        .arg(file.path())
        .args(flags)
        .arg(follow)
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
fn test_tail_follow_flag_accepted() {
    let file = log(&["line 1", "line 2"]);
    let out = follow(&[], &file, "line 2\n");
    assert_eq!(out, "2 lines (of 2):\n\nline 1\nline 2\n");
}

#[test]
fn test_tail_follow_with_errors_filter() {
    let file = log(&["INFO: starting", "ERROR: failed", "FATAL: crash"]);
    let out = follow(&["--errors"], &file, "FATAL: crash");
    assert!(out.contains("Errors (2/3)"), "{out}");
    assert!(out.contains("ERR ERROR: failed"), "{out}");
    assert!(!out.contains("INFO: starting"), "{out}");
}

/// The first document was held back until the next line, and came glued to it.
#[test]
fn test_tail_follow_json_output() {
    let file = log(&["line 1", "ERROR: test"]);
    let out = follow(&["--json"], &file, "}\n");
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["lines"][0]["line"], "line 1");
    assert_eq!(doc["lines"][0]["is_error"], false);
    assert_eq!(doc["lines"][1]["line"], "ERROR: test");
    assert_eq!(doc["lines"][1]["is_error"], true);
}

#[test]
fn test_tail_follow_csv_output() {
    let file = log(&["line 1", "line 2"]);
    let out = follow(&["--csv"], &file, "2,line 2,false\n");
    assert!(out.starts_with("line_number,line,is_error\n"), "{out}");
    assert!(out.contains("1,line 1,false\n"), "{out}");
}

#[test]
fn test_tail_follow_compact_output() {
    let file = log(&["line 1", "ERROR: test"]);
    let out = follow(&["--compact"], &file, "ERR ERROR: test\n");
    assert!(out.starts_with("2 lines (of 2):"), "{out}");
    assert!(out.contains("\nline 1\n"), "{out}");
}

#[test]
fn test_tail_follow_agent_output() {
    let file = log(&["INFO: normal log", "ERROR: error log"]);
    let out = follow(&["--agent"], &file, "ERR ERROR: error log\n");
    assert!(out.starts_with("File: "), "{out}");
    assert!(out.contains("Lines: 2 of 2 total"), "{out}");
    assert!(out.contains("INFO: normal log"), "{out}");
}

#[test]
fn test_tail_follow_with_custom_line_count() {
    let lines: Vec<String> = (1..=20).map(|i| format!("line {i}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let out = follow(&["--lines", "5"], &log(&lines), "line 20\n");
    assert!(out.contains("line 16\n"), "{out}");
    assert!(!out.contains("line 15\n"), "{out}");
}

#[test]
fn test_tail_follow_shorthand_f() {
    let file = log(&["line 1"]);
    let long = follow_with("--follow", &[], &file, "line 1\n");
    assert_eq!(follow_with("-f", &[], &file, "line 1\n"), long);
}

#[test]
fn test_tail_follow_empty_file() {
    let out = follow(&[], &log(&[]), "File is empty");
    assert!(!out.contains("lines (of"), "{out}");
}
