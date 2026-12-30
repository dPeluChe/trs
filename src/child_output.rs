//! Reads what a command prints until the command ends. A process it leaves
//! behind (a server, `sleep 60 &`) keeps the pipe open, so waiting for the end
//! of the pipe would hang for as long as that process lives.

use std::io::Read;
use std::os::fd::AsRawFd;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Silence after the command's end that counts as "nothing more is coming".
const QUIET: Duration = Duration::from_millis(250);
/// Longest wait after the end, for a leftover process that never goes quiet.
const LIMIT: Duration = Duration::from_secs(1);

struct Stream<R> {
    pipe: Option<R>,
    bytes: Vec<u8>,
}

impl<R: Read + AsRawFd + Into<Stdio>> Stream<R> {
    fn new(pipe: Option<R>) -> Self {
        if let Some(p) = &pipe {
            crate::fd_mode::set_nonblocking(p.as_raw_fd(), true);
        }
        Self {
            pipe,
            bytes: Vec::new(),
        }
    }

    fn poll_fd(&self) -> libc::pollfd {
        libc::pollfd {
            // A negative fd is ignored by poll(2).
            fd: self.pipe.as_ref().map_or(-1, AsRawFd::as_raw_fd),
            events: libc::POLLIN,
            revents: 0,
        }
    }

    /// Takes what is there now; true if there was something.
    fn drain(&mut self) -> bool {
        let before = self.bytes.len();
        let Some(pipe) = &mut self.pipe else {
            return false;
        };
        match pipe.read_to_end(&mut self.bytes) {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            _ => self.pipe = None,
        }
        self.bytes.len() > before
    }

    /// Someone must keep reading, or the process left behind would die writing.
    fn hand_over(&mut self) -> bool {
        let Some(pipe) = self.pipe.take() else {
            return false;
        };
        crate::fd_mode::set_nonblocking(pipe.as_raw_fd(), false);
        let _ = Command::new("cat")
            .stdin(pipe)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        true
    }
}

/// `ended` runs once the child was waited for: its pid is free from then on.
pub(crate) fn wait(mut child: Child, ended: impl Fn()) -> std::io::Result<Output> {
    drop(child.stdin.take());
    let mut out = Stream::new(child.stdout.take());
    let mut err = Stream::new(child.stderr.take());
    let mut end = None;
    let mut last_data = Instant::now();
    while out.pipe.is_some() || err.pipe.is_some() {
        let mut fds = [out.poll_fd(), err.poll_fd()];
        // SAFETY: `fds` is a valid array of two entries for the whole call.
        unsafe { libc::poll(fds.as_mut_ptr(), 2, 50) };
        if out.drain() | err.drain() {
            last_data = Instant::now();
        }
        if end.is_none() {
            end = child.try_wait()?.map(|status| (status, Instant::now()));
            if end.is_some() {
                ended();
                last_data = Instant::now();
            }
        }
        if let Some((_, at)) = end {
            if last_data.elapsed() > QUIET || at.elapsed() > LIMIT {
                break;
            }
        }
    }
    if out.hand_over() | err.hand_over() {
        eprintln!("[trs] the command ended; a process it left running still has its output open, and what it prints from now on is not shown");
    }
    let status = match end {
        Some((status, _)) => status,
        None => child.wait()?,
    };
    ended();
    Ok(Output {
        status,
        stdout: out.bytes,
        stderr: err.bytes,
    })
}
