//! Blocking mode of a file descriptor.

pub(crate) fn set_nonblocking(fd: libc::c_int, on: bool) {
    // SAFETY: fcntl on a descriptor number; a bad one returns an error.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags < 0 {
            return;
        }
        let wanted = if on {
            flags | libc::O_NONBLOCK
        } else {
            flags & !libc::O_NONBLOCK
        };
        if wanted != flags {
            libc::fcntl(fd, libc::F_SETFL, wanted);
        }
    }
}

/// An agent can hand over a non-blocking pipe as stdout; `print!` panics on it
/// as soon as the reader is slow. Only pipes: a terminal is shared.
pub(crate) fn make_std_pipes_blocking() {
    for fd in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        // SAFETY: `stat` is plain data that fstat fills in.
        let kind = unsafe {
            let mut stat: libc::stat = std::mem::zeroed();
            if libc::fstat(fd, &mut stat) != 0 {
                continue;
            }
            stat.st_mode & libc::S_IFMT
        };
        if kind == libc::S_IFIFO || kind == libc::S_IFSOCK {
            set_nonblocking(fd, false);
        }
    }
}
