//! Safety locks on the rewrite hook. A rewrite may only insert `trs` in front
//! of a command; anything else changes what the shell runs. Incident
//! 2026-11-29: `S=x && rm -rf $S/*` became `S=x trs && ...` and ran `rm -rf /*`.

use crate::text_util::cmd_basename;

/// Programs that delete, move or overwrite things, or run as another user.
/// They print next to nothing, so wrapping them saves nothing and any rewrite
/// bug lands on a destructive command.
const NEVER_WRAP: &[&str] = &[
    "rm", "rmdir", "unlink", "shred", "srm", "mv", "cp", "ln", "dd", "install", "truncate",
    "chmod", "chown", "chgrp", "chflags", "xattr", "kill", "killall", "pkill", "diskutil", "newfs",
    "sudo", "doas", "su",
];

/// True when `cmd` (env prefix and wrappers already stripped) must run as is.
pub(crate) fn never_wrap(cmd: &str) -> bool {
    let mut words = cmd.split_whitespace();
    let program = cmd_basename(words.next().unwrap_or(""));
    if NEVER_WRAP.contains(&program) || program.starts_with("mkfs") {
        return true;
    }
    // `find -delete` / `-exec rm` deletes as it lists.
    program == "find"
        && words.any(|w| matches!(w, "-delete" | "-exec" | "-execdir" | "-ok" | "-okdir"))
}

const OPERATORS: &[&str] = &["&&", "||", ";", "|", "&", "|&"];

/// True when `rewritten` is `original` with only `trs` words inserted, each
/// one in front of a command it may wrap. Any other difference rejects it.
pub(crate) fn rewrite_is_sound(original: &str, rewritten: &str) -> bool {
    let trs = crate::rewrite_decide::trs_bin();
    let orig: Vec<&str> = original.split_whitespace().collect();
    let new: Vec<&str> = rewritten.split_whitespace().collect();
    let mut j = 0;
    for (i, &word) in new.iter().enumerate() {
        if orig.get(j) == Some(&word) {
            j += 1;
            continue;
        }
        if word != trs {
            return false;
        }
        // `S=x trs && ...`: trs with no command after it.
        let Some(&next) = new.get(i + 1) else {
            return false;
        };
        if OPERATORS.contains(&next) || next.starts_with(['>', '<', ')', '#']) {
            return false;
        }
        let rest: Vec<&str> = new[i + 1..]
            .iter()
            .take_while(|w| !OPERATORS.contains(w))
            .copied()
            .collect();
        if never_wrap(&rest.join(" ")) {
            return false;
        }
    }
    j == orig.len()
}

#[cfg(test)]
#[path = "rewrite_guard_tests.rs"]
mod tests;
