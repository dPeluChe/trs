//! Refuses agent commands that skip the git hooks (`git commit -n`,
//! `git push --no-verify`). Reads the original text, before any other decision:
//! a pipe, a newline or `$(...)` elsewhere in it must not hide the option.

/// Exits 2, which stops the agent's call, when `cmd` skips the git hooks.
pub(crate) fn block(cmd: &str) {
    if skips_git_hooks(cmd) {
        eprintln!("[trs] blocked: --no-verify is not allowed (protects pre-commit hooks)");
        std::process::exit(2);
    }
}

/// Words that may stand before the program without changing which one runs.
const LEADS: &[&str] = &[
    "{", "!", "if", "then", "else", "elif", "do", "while", "until", "time", "command", "builtin",
    "exec", "nohup", "noglob", "env", "sudo", "trs",
];

/// Whether a `git commit` / `git push` in `cmd` skips the hooks: a real
/// `--no-verify`, or for commit a short `-n` (alone or in a cluster like
/// `-an`). `push -n` is `--dry-run`; option values and quoted text are data.
fn skips_git_hooks(cmd: &str) -> bool {
    cmd.contains("git")
        && crate::shell_lex::commands(cmd).iter().any(|words| {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            command_skips(&words)
        })
}

fn command_skips(words: &[&str]) -> bool {
    let Some((&first, args)) = words.split_first() else {
        return false;
    };
    // The documented way out, for a person who wants it.
    if first.starts_with("TRS_SKIP=") || first.starts_with("TRS_DISABLE=") {
        return false;
    }
    if crate::rewrite_decide::looks_like_env_assignment(first) {
        return command_skips(args);
    }
    let program = crate::text_util::cmd_basename(first);
    match program {
        _ if LEADS.contains(&program) => command_skips(&args[lead_options(program, args)..]),
        "timeout" | "gtimeout" => crate::classifier_args::timeout_inner_at(args)
            .is_some_and(|inner| command_skips(&args[inner..])),
        "bash" | "sh" | "zsh" | "dash" => args
            .iter()
            .position(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('c'))
            .and_then(|i| args[i + 1..].iter().find(|a| !a.starts_with('-')))
            .is_some_and(|script| skips_git_hooks(script)),
        "git" => match crate::rewrite_guard::git_subcommand_at(args).map(|i| args.split_at(i).1) {
            Some(["commit", args @ ..]) => {
                let long = ["--message", "--file", "--reuse-message", "--reedit-message"];
                has_no_verify(args, &long, "mFCct", true)
            }
            Some(["push", args @ ..]) => {
                let long = ["--push-option", "--repo", "--receive-pack"];
                has_no_verify(args, &long, "o", false)
            }
            _ => false,
        },
        _ => false,
    }
}

/// How many words the lead's own options take (`sudo -u root git ...`).
fn lead_options(program: &str, args: &[&str]) -> usize {
    let with_value: &[&str] = match program {
        "sudo" => &["-u", "-g", "-h", "-p", "-C", "-D", "-R", "-T", "-U"],
        "env" => &["-u", "-C"],
        "exec" => &["-a"],
        "time" => &["-f", "-o"],
        _ => &[],
    };
    let mut at = 0;
    while let Some(option) = args.get(at).filter(|a| a.starts_with('-')) {
        at += 1 + usize::from(with_value.contains(option));
    }
    at.min(args.len())
}

/// `long` and `short` name the options whose value is the next word.
fn has_no_verify(args: &[&str], long: &[&str], short: &str, n_skips: bool) -> bool {
    let mut it = args.iter().copied();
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

#[cfg(test)]
#[path = "rewrite_hook_skip_tests.rs"]
mod tests;
