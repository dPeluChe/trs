//! Stopping trs stops the command it runs.
#![cfg(unix)]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_sigterm_to_trs_ends_its_child_with_the_same_status() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("pid");
    let script = format!("echo $$ > '{}'; exec sleep 60", pid_file.display());
    let mut trs = Command::new(env!("CARGO_BIN_EXE_trs"))
        .args(["sh", "-c", &script])
        .env("TRS_HOME", dir.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    let child = loop {
        let pid = std::fs::read_to_string(&pid_file).unwrap_or_default();
        if pid.ends_with('\n') {
            break pid.trim().to_string();
        }
        assert!(Instant::now() < deadline, "the command never started");
        std::thread::sleep(Duration::from_millis(20));
    };
    // The handler is set right after the spawn; the script may win that race.
    std::thread::sleep(Duration::from_millis(200));

    let kill = |args: &[&str]| Command::new("kill").args(args).status().unwrap();
    assert!(kill(&["-TERM", &trs.id().to_string()]).success());
    assert_eq!(trs.wait().unwrap().code(), Some(143));
    let alive = Command::new("kill")
        .args(["-0", &child])
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!alive.success(), "the command outlived trs");
}

/// A script that starts a server and ends must not hold trs until the server
/// stops, and the server must survive writing afterwards.
#[test]
fn a_process_left_running_does_not_hold_trs() {
    let dir = tempfile::tempdir().unwrap();
    let mark = dir.path().join("mark");
    let script = format!(
        "(sleep 3; echo late; echo late >&2; echo alive > '{}'; sleep 20) & echo started; exit 4",
        mark.display()
    );
    let start = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_trs"))
        .args(["sh", "-c", &script])
        .env("TRS_HOME", dir.path())
        .output()
        .unwrap();
    assert!(start.elapsed() < Duration::from_secs(15), "trs waited");
    assert_eq!(out.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&out.stdout).contains("started"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("left running"));
    let deadline = Instant::now() + Duration::from_secs(20);
    while !mark.exists() {
        assert!(Instant::now() < deadline, "the process died writing");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_big_output_arrives_whole() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_trs"))
        .args(["--raw", "sh", "-c", "seq 1 200000; seq 1 200000 >&2"])
        .env("TRS_HOME", dir.path())
        .output()
        .unwrap();
    let all: String = (1..=200_000).map(|n| format!("{n}\n")).collect();
    assert!(
        String::from_utf8_lossy(&out.stdout) == all,
        "stdout differs"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr) == all,
        "stderr differs"
    );
}
