//! A program a test creates and then runs, for `tests/` and the tests in `src/`.

use std::path::Path;
use std::process::Command;

/// An executable file with this text, written by another process: a file open
/// for writing here is also open, for an instant, in any child another test
/// starts, and Linux refuses to run it meanwhile ("Text file busy").
pub fn write_program(path: &Path, text: &str) {
    let script = "printf %s \"$1\" > \"$2\" && chmod 755 \"$2\"";
    let mut sh = Command::new("/bin/sh");
    sh.args(["-c", script, "sh", text]).arg(path);
    assert!(sh.status().unwrap().success(), "{}", path.display());
}
