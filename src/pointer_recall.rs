//! How often a `[trs] full output: <path>` pointer is followed. The run that
//! prints one marks its history line (`ptr`); a later shell command that reads
//! a saved file shows up by its path, in the history or in the log of file reads.

use crate::read_log::ReadEntry;
use crate::tracker::HistoryEntry;
use std::sync::atomic::{AtomicBool, Ordering};

static PRINTED: AtomicBool = AtomicBool::new(false);

/// Call when this process saved a raw output and is about to point at it.
pub(crate) fn note_pointer() {
    PRINTED.store(true, Ordering::Relaxed);
}

pub(crate) fn printed() -> bool {
    PRINTED.load(Ordering::Relaxed)
}

/// (runs that printed a pointer, shell commands that read a saved file back).
/// A read through the agent's own file tool reaches neither log, so the
/// second figure is a lower bound.
pub(crate) fn recall(entries: &[HistoryEntry], noted: &[ReadEntry]) -> (usize, usize) {
    let saved = |text: &str| text.contains("/tee/") && text.contains(".log");
    let pointers = entries.iter().filter(|e| e.ptr == Some(true)).count();
    let ran = entries
        .iter()
        .filter(|e| e.bypass.is_none() && saved(&e.cmd));
    let as_written = noted.iter().filter(|r| r.files.iter().any(|f| saved(f)));
    (pointers, ran.count() + as_written.count())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(cmd: &str, ptr: Option<bool>, bypass: Option<bool>) -> HistoryEntry {
        HistoryEntry {
            cmd: cmd.into(),
            bypass,
            ptr,
            ..Default::default()
        }
    }

    #[test]
    fn counts_pointers_and_shell_reads_of_saved_files() {
        let entries = [
            entry("git show --stat", Some(true), None),
            entry("cargo test", Some(true), None),
            entry("git status", None, None),
            entry("cat /home/u/.trs/tee/17_git_show.log", None, None),
            entry("cat /home/u/.trs/tee/18_x.log", None, Some(true)),
        ];
        assert_eq!(recall(&entries, &[]), (2, 1));
        let noted = ["/home/u/.trs/tee/17_git_show.log", "/x/a.rs"].map(|f| ReadEntry {
            ts: 1,
            agent: None,
            ctx: None,
            files: vec![f.into()],
        });
        assert_eq!(recall(&entries, &noted), (2, 2));
    }
}
