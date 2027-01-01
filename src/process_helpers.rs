//! Helper functions for process execution.

use std::io::{self, Read};
use std::process::ExitStatus;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::ProcessError;

/// A signal leaves no exit code; 128+N is what a shell reports for it.
pub fn exit_code_of(status: &ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(status) {
        return 128 + signal;
    }
    status.code().unwrap_or(1)
}

/// Exit code and message for a command that never started.
pub fn spawn_failure(cmd: &str, error: &io::Error) -> (i32, String) {
    if error.kind() == io::ErrorKind::NotFound {
        return (127, format!("Command not found: {}", cmd));
    }
    (126, format!("Failed to execute '{}': {}", cmd, error))
}

/// Classify a spawn error into a more specific ProcessError.
pub(super) fn classify_spawn_error(command: &str, error: io::Error) -> ProcessError {
    match error.kind() {
        io::ErrorKind::NotFound => ProcessError::CommandNotFound {
            command: command.to_string(),
        },
        io::ErrorKind::PermissionDenied => ProcessError::PermissionDenied {
            command: command.to_string(),
        },
        _ => ProcessError::SpawnFailed {
            command: command.to_string(),
            message: error.to_string(),
        },
    }
}

/// Reads a child's pipes on their own threads. Waiting first would deadlock
/// once a child fills the OS pipe buffer (64 KB) and blocks on write.
pub(super) struct OutputReaders {
    stdout: Option<JoinHandle<String>>,
    stderr: Option<JoinHandle<String>>,
}

impl OutputReaders {
    pub(super) fn start(child: &mut std::process::Child) -> Self {
        Self {
            stdout: child.stdout.take().map(drain),
            stderr: child.stderr.take().map(drain),
        }
    }

    pub(super) fn finish(self) -> (String, String) {
        (collect(self.stdout), collect(self.stderr))
    }
}

fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe.read_to_end(&mut buf);
        String::from_utf8(buf)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    })
}

fn collect(reader: Option<JoinHandle<String>>) -> String {
    reader.and_then(|r| r.join().ok()).unwrap_or_default()
}

/// Extension trait for Child to support timeout.
pub(super) trait ChildExt {
    fn wait_timeout(&mut self, timeout: Duration) -> io::Result<Option<ExitStatus>>;
}

impl ChildExt for std::process::Child {
    fn wait_timeout(&mut self, timeout: Duration) -> io::Result<Option<ExitStatus>> {
        // Simple polling implementation
        // For production, consider using the `wait-timeout` crate
        let start = Instant::now();
        loop {
            match self.try_wait()? {
                Some(status) => return Ok(Some(status)),
                None => {
                    if start.elapsed() >= timeout {
                        return Ok(None);
                    }
                    // Small sleep to avoid busy-waiting
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    }
}

/// Every `program` in PATH, first match first, one per PATH entry. Looked up
/// here because a minimal Linux image has no `which`.
#[cfg(unix)]
pub fn all_in_path(program: &str) -> Vec<String> {
    use std::os::unix::fs::PermissionsExt;
    let runs = |path: &std::path::PathBuf| {
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join(program))
        .filter(runs)
        .map(|found| found.display().to_string())
        .collect()
}

/// On Windows `where` knows which extensions run.
#[cfg(windows)]
pub fn all_in_path(program: &str) -> Vec<String> {
    let found = std::process::Command::new("where").arg(program).output();
    let Some(found) = found.ok().filter(|out| out.status.success()) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&found.stdout)
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect()
}
