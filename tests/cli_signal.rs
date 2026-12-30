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
