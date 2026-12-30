//! Which invocations trs leaves byte for byte: commands whose stdout is the
//! payload, plus the flags and shapes that make any command's output data
//! (`--jq`, `git show REV:path`, `bash -c "cut ..."`). Re-exported from
//! `command_registry`, whose `REGISTRY` rows reference `VERBATIM_COMMANDS`.

/// Commands whose stdout IS the payload: a byte-level transform or re-layout
/// of their input, where runs of spaces and blank lines carry meaning. Generic
/// compression collapses exactly those, so `awk 'NR<=4' x.py` came back with
/// every indent flattened to one space, which is broken Python, not a terser
/// rendering of it. trs passes these through untouched: no rewrite (except
/// `FILE_READERS`, for the repeat marker), and no compression when invoked
/// directly.
///
/// Referenced by the `REGISTRY` row in command_registry.rs, so the list lives in one place.
pub(crate) const VERBATIM_COMMANDS: &[&str] = &[
    "awk", "base64", "basenc", "cat", "column", "comm", "cut", "expand", "fold", "head", "hexdump",
    "iconv", "join", "jq", "nl", "od", "paste", "printf", "rev", "sed", "sort", "strings", "tac",
    "tr", "unexpand", "uniq", "xxd", "yq",
];

/// Verbatim commands that read files: wrapped only to mark a repeated read
/// (repeat_output.rs). Not `tail`, whose follow mode never ends.
const FILE_READERS: &[&str] = &["cat", "head", "sed", "nl", "awk", "tac"];

pub(crate) fn is_file_read(cmd: &str) -> bool {
    FILE_READERS.contains(&cmd)
}

/// Whether trs must hand this command's output back byte for byte.
pub(crate) fn is_verbatim_command(cmd: &str) -> bool {
    VERBATIM_COMMANDS.contains(&cmd)
}

/// Flags by which a caller says "give me exactly these fields and nothing
/// else". Their output is already the answer, so a parser that prunes it
/// removes something the caller named on purpose: `gh api --jq '{name, url}'`
/// returns valid JSON that the gh-api pruner would strip `url` out of.
///
/// A table rather than an inline `cmd == "gh"` check, so the next tool with a
/// selector is one row and not another special case in a shared predicate.
/// Keyed by `(binary, subcommand)`: the same short flag means different things
/// under different subcommands of the same tool.
const FIELD_SELECTOR_FLAGS: &[(&str, &str, &[&str])] = &[
    ("gh", "api", &["--jq", "-q", "--template", "-t"]),
    // A patch, a stat table, a graph or a custom format is the layout the
    // caller asked for. The log parser flattened each into one line.
    (
        "git",
        "log",
        &[
            "-p",
            "--patch",
            "-u",
            "--stat",
            "--numstat",
            "--shortstat",
            "--name-only",
            "--name-status",
            "--format",
            "--pretty",
            "--graph",
        ],
    ),
    ("git", "diff", DIFF_LAYOUT_FLAGS),
    ("git", "show", DIFF_LAYOUT_FLAGS),
];

/// The diff parser reads patches and `--stat`; any other layout has no hunks,
/// so it came out as `diff: empty` or `(+0 -0)`.
const DIFF_LAYOUT_FLAGS: &[&str] = &[
    "-p",
    "-u",
    "--patch",
    "--binary",
    "--name-only",
    "--name-status",
    "--numstat",
    "--shortstat",
    "--raw",
    "--summary",
    "--dirstat",
    "--compact-summary",
    "--patch-with-stat",
    "--patch-with-raw",
    "--word-diff",
    "--word-diff-regex",
    "--color-words",
    "--format",
    "--pretty",
];

/// Whether the caller pre-selected their fields on this command line.
fn caller_selected_fields(cmd: &str, rest: &str) -> bool {
    // Gated on the subcommand, not just the binary: `-t` is `--template` on
    // `gh api` but `--title` on `gh pr create`, `gh release create` and
    // `gh issue create`, which would otherwise lose their compression.
    let mut toks = rest.split_whitespace();
    let Some(sub) = toks.next() else {
        return false;
    };
    FIELD_SELECTOR_FLAGS.iter().any(|(bin, subcmd, flags)| {
        *bin == cmd
            && *subcmd == sub
            && toks.clone().any(|t| {
                let flag = t.split_once('=').map_or(t, |(f, _)| f);
                flags.contains(&flag)
            })
    })
}

/// `git show <rev>:<path>` prints a file, and a file's whitespace is its
/// layout: the generic pass flattened YAML and Python indentation to one space.
fn git_show_blob(cmd: &str, rest: &str) -> bool {
    if cmd != "git" {
        return false;
    }
    let mut after_show = rest.split_whitespace().skip_while(|t| *t != "show");
    after_show.next().is_some() && after_show.any(|t| !t.starts_with('-') && t.contains(':'))
}

/// `tail` of anything but a `.log` is a file's last lines, not a log: the log
/// parser tagged a YAML comment containing "failure" with a leading `ERR`.
fn tail_of_a_file(cmd: &str, rest: &str) -> bool {
    cmd == "tail"
        && rest
            .split_whitespace()
            .filter(|t| !t.starts_with('-') && t.parse::<i64>().is_err())
            .any(|t| !t.ends_with(".log"))
}

/// `-c` or a short cluster ending in it (`-lc`, `-ec`); `--norc` or `-rcfile` is not.
pub(crate) fn is_shell_command_flag(t: &str) -> bool {
    t.len() >= 2
        && t.starts_with('-')
        && t.ends_with('c')
        && t[1..].bytes().all(|b| b.is_ascii_alphabetic())
        && !t.starts_with("--")
}

/// Same question, seeing through a shell wrapper: `bash -c "column -t x"`
/// must be left alone exactly like a bare `column -t x`. `rest` is whatever
/// follows the binary, either the raw remainder of the line (the hook, which
/// has not tokenized yet) or the joined argv (the executor, which has).
///
/// Deliberately looser than `unwrap_shell_c`: that gate has to be strict
/// because it picks a parser, and the wrong pick produces garbage. Here the
/// only decision is "leave the bytes alone", where a false positive costs
/// some compression and a false negative corrupts output.
pub(crate) fn is_verbatim_invocation(cmd: &str, rest: &str) -> bool {
    if is_verbatim_command(cmd)
        || caller_selected_fields(cmd, rest)
        || git_show_blob(cmd, rest)
        || tail_of_a_file(cmd, rest)
    {
        return true;
    }
    if !matches!(cmd, "bash" | "sh" | "zsh" | "dash") {
        return false;
    }
    shell_script(rest).is_some_and(|script| {
        crate::shell_lex::commands(script).iter().any(|words| {
            let mut words = words
                .iter()
                .skip_while(|w| crate::rewrite_decide::looks_like_env_assignment(w));
            words.next().is_some_and(|prog| {
                let args: Vec<&str> = words.map(String::as_str).collect();
                let args = args.join(" ");
                // One level: a shell inside the script reads its own `-c`.
                let shell = matches!(
                    crate::text_util::cmd_basename(prog),
                    "bash" | "sh" | "zsh" | "dash"
                );
                !shell && is_verbatim_invocation(crate::text_util::cmd_basename(prog), &args)
            })
        })
    })
}

/// What follows `-c`, without the quotes the hook still sees around it.
pub(crate) fn shell_script(rest: &str) -> Option<&str> {
    let flag = rest.split_whitespace().find(|t| is_shell_command_flag(t))?;
    let mut after = rest[flag.as_ptr() as usize - rest.as_ptr() as usize + flag.len()..].trim();
    // More options may follow: `bash -c -e "script"`.
    while let Some((_, rest)) = after
        .split_once(char::is_whitespace)
        .filter(|(word, _)| word.starts_with('-'))
    {
        after = rest.trim_start();
    }
    let quoted = ['"', '\'']
        .iter()
        .find_map(|q| after.strip_prefix(*q)?.strip_suffix(*q));
    Some(quoted.unwrap_or(after))
}

#[cfg(test)]
#[path = "command_verbatim_tests.rs"]
mod tests;
