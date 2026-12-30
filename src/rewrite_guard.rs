//! Safety locks on the rewrite hook. A rewrite may only insert `trs` in front
//! of a command; anything else changes what the shell runs. Incident
//! 2026-11-29: `S=x && rm -rf $S/*` became `S=x trs && ...` and ran `rm -rf /*`.

use crate::text_util::cmd_basename;

/// Programs that delete, move or overwrite things, or run as another user.
/// They print next to nothing, so wrapping them saves nothing; keeping them
/// out means no rewrite bug can ever land on them.
const NEVER_WRAP: &[&str] = &[
    "rm", "rmdir", "unlink", "shred", "srm", "mv", "cp", "ln", "dd", "install", "truncate",
    "chmod", "chown", "chgrp", "chflags", "xattr", "kill", "killall", "pkill", "diskutil", "newfs",
    "sudo", "doas", "su",
];

/// Shell builtins and keywords: `trs X` runs X as a child process, so a builtin
/// that sets state (`read S`, `declare S=x`, `: ${S:=x}`) would leave `$S`
/// unset in the shell, the same failure as the 2026-11-29 incident. `echo`,
/// `type` and `which` differ too: a child cannot see aliases or functions.
const SHELL_ONLY: &[&str] = &[
    "[[",
    ":",
    "true",
    "false",
    "echo",
    "type",
    "which",
    "whence",
    "where",
    "cd",
    "export",
    "set",
    "unset",
    "source",
    ".",
    "exit",
    "return",
    "alias",
    "unalias",
    "exec",
    "declare",
    "typeset",
    "local",
    "readonly",
    "integer",
    "float",
    "let",
    "eval",
    "read",
    "mapfile",
    "readarray",
    "vared",
    "print",
    "shopt",
    "setopt",
    "unsetopt",
    "emulate",
    "trap",
    "umask",
    "ulimit",
    "pushd",
    "popd",
    "dirs",
    "wait",
    "jobs",
    "fg",
    "bg",
    "disown",
    "hash",
    "rehash",
    "unhash",
    "getopts",
    "zparseopts",
    "shift",
    "break",
    "continue",
    "times",
    "fc",
    "history",
    "logout",
    "suspend",
    "caller",
    "compgen",
    "complete",
    "compopt",
    "bind",
    "bindkey",
    "coproc",
    "enable",
    "autoload",
    "zmodload",
    "zstyle",
];

/// Programs that need a terminal: under trs their output is a pipe, so an
/// editor or pager breaks and a REPL waits for input the agent cannot see.
// `ssh`: 537 wraps in 30 days saved 1.9%, and wrapping held a long session's output.
const INTERACTIVE: &[&str] = &[
    "vi", "vim", "nvim", "nano", "emacs", "less", "more", "most", "man", "top", "htop", "btop",
    "watch", "tmux", "screen", "ssh", "mosh", "telnet", "ftp", "sftp",
];

/// Interpreters and clients that open a REPL when given no arguments.
const REPL_WHEN_BARE: &[&str] = &[
    "python",
    "python3",
    "node",
    "deno",
    "bun",
    "irb",
    "ruby",
    "bc",
    "psql",
    "mysql",
    "sqlite3",
    "redis-cli",
    "mongosh",
    "lua",
    "R",
    "ghci",
    "iex",
];

/// True when `cmd` must run as written: its real program, past any env prefix
/// or wrapper (`time`, `timeout 5`, `nix develop -c`), is on the list above.
pub(crate) fn never_wrap(cmd: &str) -> bool {
    let cmd = crate::rewrite_permissions::strip_wrappers(cmd.trim());
    let words: Vec<&str> = cmd.split_whitespace().collect();
    let Some((&first, args)) = words.split_first() else {
        return false;
    };
    let program = cmd_basename(first);
    match program {
        // Bare `env` prints the environment; with arguments it runs a command.
        "env" | "nice" | "xargs" => !args.is_empty(),
        "git" => match git_subcommand(args) {
            Some("clean") => true,
            Some("reset") => args.contains(&"--hard"),
            _ => false,
        },
        // `printf -v S ...` assigns S in the shell, like `read`.
        "printf" => args.first() == Some(&"-v"),
        "rsync" => args.iter().any(|a| a.starts_with("--delete")),
        // `find -delete`, or `-exec rm {} +`: deletes as it lists.
        "find" => args.iter().enumerate().any(|(i, a)| {
            *a == "-delete"
                || matches!(*a, "-exec" | "-execdir" | "-ok" | "-okdir")
                    && args.get(i + 1).is_some_and(|p| never_wrap(p))
        }),
        _ => {
            is_redirect(first)
                || INTERACTIVE.contains(&program)
                || args.is_empty() && REPL_WHEN_BARE.contains(&program)
                || crate::main_args::is_trs_subcommand(first)
                || NEVER_WRAP.contains(&program)
                || SHELL_ONLY.contains(&first)
                || first.starts_with(['(', '{', '!'])
                || program.starts_with("mkfs")
        }
    }
}

/// `git -C dir -c k=v clean`: the first word that is not a global option.
fn git_subcommand<'a>(args: &[&'a str]) -> Option<&'a str> {
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        match a {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => {
                it.next();
            }
            _ if a.starts_with('-') => {}
            _ => return Some(a),
        }
    }
    None
}

/// Words split on whitespace outside quotes, so `"a  b"` stays one word with
/// its spacing and a change inside quotes cannot hide.
pub(crate) fn words(cmd: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let cuts = crate::rewrite_decide::unquoted_indices(cmd)
        .filter(|&i| cmd.as_bytes()[i].is_ascii_whitespace());
    for cut in cuts.chain([cmd.len()]) {
        if cut > start {
            out.push(&cmd[start..cut]);
        }
        start = cut + 1;
    }
    out
}

/// Whether a `git commit` / `git push` in `cmd` skips the hooks: a real
/// `--no-verify`, or for commit a short `-n` (alone or in a cluster like
/// `-an`). `push -n` is `--dry-run`; option values and quoted text are data.
pub(crate) fn skips_git_hooks(cmd: &str) -> bool {
    words(cmd)
        .split(|w| is_operator(w))
        .any(|segment| match segment {
            ["git", "commit", args @ ..] => {
                let long = ["--message", "--file", "--reuse-message", "--reedit-message"];
                has_no_verify(args, &long, "mFCct", true)
            }
            ["git", "push", args @ ..] => {
                let long = ["--push-option", "--repo", "--receive-pack"];
                has_no_verify(args, &long, "o", false)
            }
            _ => false,
        })
}

/// `long` and `short` name the options whose value is the next word.
fn has_no_verify(args: &[&str], long: &[&str], short: &str, n_skips: bool) -> bool {
    let mut it = args.iter().map(|w| w.trim_matches(['"', '\'']));
    while let Some(w) = it.next() {
        match w {
            "--" => return false,
            "--no-verify" => return true,
            _ if long.contains(&w) => {
                it.next();
            }
            _ if w.starts_with('-') && !w.starts_with("--") => {
                for (i, c) in w[1..].char_indices() {
                    // `-uno` and `-Skey` carry their value attached.
                    if matches!(c, 'u' | 'S') {
                        break;
                    }
                    if c == 'n' && n_skips {
                        return true;
                    }
                    if short.contains(c) {
                        // `-m msg` takes the next word; `-mmsg` carries it.
                        if i + 2 == w.len() {
                            it.next();
                        }
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// `>f`, `2>/dev/null`, `3>&1`, `&>f`, `<in`: a word that redirects, not a
/// program. `exec 2>/dev/null` wrapped as `exec trs 2>/dev/null` ended the shell.
fn is_redirect(w: &str) -> bool {
    let w = w.trim_start_matches(|c: char| c.is_ascii_digit());
    w.starts_with(['>', '<']) || w.starts_with("&>")
}

fn is_operator(w: &str) -> bool {
    matches!(w, "&&" | "||" | ";" | "|" | "&" | "|&")
}

fn is_trs_tag(w: &str) -> bool {
    use crate::repeat_output::{valid_id, valid_key};
    w.strip_prefix("TRS_AGENT=").is_some_and(valid_id)
        || w.strip_prefix("TRS_CTX=").is_some_and(valid_key)
}

/// The hook's last word on a rewrite: sound, or exactly the opt-in pipefail
/// wrap of `original` (it adds a guard, never trs).
pub(crate) fn accepted(original: &str, rewritten: &str) -> bool {
    rewrite_is_sound(original, rewritten)
        || crate::rewrite_pipe_status::wrap(original.trim()).as_deref() == Some(rewritten)
}

/// True when `rewritten` is `original` plus only `trs` before a command and
/// `TRS_AGENT=<agent>` / `TRS_CTX=<key>` at the head of a segment. Any other difference (the
/// incident's `S=x trs && ...`, a changed word, a wrapped `rm`) rejects it.
pub(crate) fn rewrite_is_sound(original: &str, rewritten: &str) -> bool {
    // A heredoc body is data: a tag after its ` && ` lands in the written file.
    if original.contains('\n') || original.contains("<<") {
        return original == rewritten;
    }
    let trs = crate::rewrite_decide::trs_bin();
    let orig = words(original);
    let new = words(rewritten);
    let mut j = 0;
    for (i, &w) in new.iter().enumerate() {
        if orig.get(j) == Some(&w) {
            j += 1;
            continue;
        }
        let seg_start = new[..i]
            .iter()
            .rposition(|w| is_operator(w))
            .map_or(0, |k| k + 1);
        let next = new.get(i + 1).copied().unwrap_or("");
        let inserted = if is_trs_tag(w) {
            new[seg_start..i].iter().all(|w| is_trs_tag(w))
        } else {
            // Only env words and wrappers may precede trs: `git trs status` is not a wrap.
            let head = new[seg_start..i].join(" ");
            w == trs
                && crate::rewrite_permissions::strip_wrappers(format!("{head} x").trim_start())
                    == "x"
                && !next.is_empty()
                && !crate::rewrite_decide::looks_like_env_assignment(next)
                && !is_redirect(next)
                && !next.starts_with([')', '#', '&', '|', ';', '-'])
                // `trs diff a b` is trs's own `diff`, which runs `a`.
                && !crate::main_args::is_trs_subcommand(next)
        };
        if !inserted {
            return false;
        }
    }
    j == orig.len() && !wraps_a_never_wrap(rewritten, &trs)
}

fn wraps_a_never_wrap(rewritten: &str, trs: &str) -> bool {
    crate::rewrite_permissions::split_segments(rewritten)
        .into_iter()
        .any(|seg| {
            let ws = words(seg);
            ws.iter()
                .position(|w| *w == trs)
                .is_some_and(|p| never_wrap(&ws[p + 1..].join(" ")))
        })
}

#[cfg(test)]
#[path = "rewrite_guard_tests.rs"]
mod tests;
