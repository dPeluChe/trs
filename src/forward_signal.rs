//! A SIGTERM sent to trs reaches the command it runs, as if trs were not
//! there: an agent that stops a command stops the command, not only trs.

use std::sync::atomic::{AtomicI32, Ordering};

static CHILD: AtomicI32 = AtomicI32::new(0);

extern "C" fn forward(signal: libc::c_int) {
    let pid = CHILD.load(Ordering::Relaxed);
    if pid > 0 {
        // SAFETY: kill(2) is async-signal-safe.
        unsafe { libc::kill(pid, signal) };
    }
}

/// Waits for `child`, forwarding SIGTERM meanwhile. SIGINT needs nothing: the
/// terminal sends it to the whole process group.
pub(crate) fn wait_with_output(
    child: std::process::Child,
) -> std::io::Result<std::process::Output> {
    CHILD.store(child.id() as i32, Ordering::Relaxed);
    let handler = forward as extern "C" fn(libc::c_int);
    // SAFETY: the handler only loads an atomic and calls kill(2).
    let previous = unsafe { libc::signal(libc::SIGTERM, handler as libc::sighandler_t) };
    // The pid is free once waited for; it must not be signalled again.
    let output = crate::child_output::wait(child, || CHILD.store(0, Ordering::Relaxed));
    // SAFETY: restores the disposition read above.
    unsafe { libc::signal(libc::SIGTERM, previous) };
    output
}
