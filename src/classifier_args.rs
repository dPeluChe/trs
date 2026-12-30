//! Argument preprocessing for the classifier: `tail -N` shorthand, git global
//! option stripping, and structured-output flag detection. Kept separate from
//! the `classify_command` dispatch so each stays focused.

/// Expand `tail -N` shorthand to `tail -n N`.
pub(crate) fn preprocess_tail_args(args: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];

        // Check if we're in a tail command context
        if i > 0 && (args[i - 1] == "tail" || is_after_tail_subcommand(args, i)) {
            // Check if this is a -N argument (negative number like -5, -20, etc.)
            if let Some(number) = arg.strip_prefix('-') {
                if let Ok(n) = number.parse::<usize>() {
                    // Transform -N to -n N
                    result.push("-n".to_string());
                    result.push(n.to_string());
                    i += 1;
                    continue;
                }
            }
        }

        result.push(arg.clone());
        i += 1;
    }

    result
}

/// Check if the current position is after a tail subcommand (accounting for global flags).
pub(crate) fn is_after_tail_subcommand(args: &[String], pos: usize) -> bool {
    // Look backwards to find if we have a "tail" command
    for j in (0..pos).rev() {
        if args[j] == "tail" {
            return true;
        }
        // If we hit another subcommand, stop looking
        if j > 0 && !args[j].starts_with('-') && args[j - 1].starts_with('-') {
            break;
        }
    }
    false
}

/// Strip git global options that appear before the subcommand.
/// Returns the args with global options removed so the subcommand can be detected.
/// Global options: -C <path>, -c <key=val>, --git-dir=<path>, --work-tree=<path>,
/// --no-pager, --no-optional-locks, --bare, --literal-pathspecs
pub(crate) fn strip_git_global_opts(args: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            // Options that consume the next argument
            "-C" | "-c" | "--git-dir" | "--work-tree" => {
                i += 2; // skip flag + value
                continue;
            }
            // Options with = syntax
            a if a.starts_with("--git-dir=")
                || a.starts_with("--work-tree=")
                || a.starts_with("-c=") =>
            {
                i += 1;
                continue;
            }
            // Standalone flags
            "--no-pager"
            | "--no-optional-locks"
            | "--bare"
            | "--literal-pathspecs"
            | "--no-replace-objects"
            | "--no-lazy-fetch" => {
                i += 1;
                continue;
            }
            _ => {
                result.push(args[i].clone());
                i += 1;
            }
        }
    }
    result
}

/// Extract the inner command from `bash -c "<script>"` / `sh -c` / `zsh -c`
/// when the script is a SINGLE simple command. Compound scripts (`;`, `|`,
/// `&&`, redirects, substitutions, quotes) return None — their output is
/// mixed, so no single parser applies and generic compression is correct.
/// Returns the inner argv (first element = binary).
pub(crate) fn unwrap_shell_c(args: &[String]) -> Option<Vec<String>> {
    // Accept `-c <script>` and fused single-flag forms (`-lc`, `-ec`);
    // nothing after the script (positional $0 args change semantics).
    let script = match args {
        [flag, script] if flag == "-c" || flag == "-lc" || flag == "-ec" => script,
        _ => return None,
    };
    if script.contains([
        ';', '|', '&', '<', '>', '`', '$', '(', ')', '{', '}', '\'', '"', '\\', '\n',
    ]) {
        return None;
    }
    let tokens: Vec<String> = script.split_whitespace().map(String::from).collect();
    if tokens.is_empty() {
        return None;
    }
    Some(tokens)
}

/// Options of `uv run`, `npx` and the like that take a separate value token.
pub(crate) const RUNNER_VALUE_OPTS: &[&str] = &[
    "--with",
    "--with-editable",
    "--with-requirements",
    "--python",
    "-p",
    "--project",
    "--directory",
    "--extra",
    "--group",
    "--env-file",
    "--package",
    "--index",
];

/// Index of the first non-option word. `npx -c` takes a shell string, which
/// has no single program to route by.
fn runner_opts_end<S: AsRef<str>>(args: &[S]) -> Option<usize> {
    let mut i = 0;
    while let Some(a) = args.get(i).map(AsRef::as_ref) {
        match a {
            "--" => return (i + 1 < args.len()).then_some(i + 1),
            "-c" | "--call" => return None,
            _ if !a.starts_with('-') => return Some(i),
            _ if RUNNER_VALUE_OPTS.contains(&a) => i += 2,
            _ => i += 1,
        }
    }
    None
}

/// The command a runner executes: its output is that command's, so the same
/// parser applies. `just` and `task` are absent: a recipe name says nothing.
pub(crate) fn unwrap_runner<'a>(cmd: &str, args: &'a [String]) -> Option<&'a [String]> {
    runner_inner_at(cmd, args).map(|i| &args[i..])
}

/// Where the inner command starts in a runner's argv (see `unwrap_runner`).
pub(crate) fn runner_inner_at<S: AsRef<str>>(cmd: &str, args: &[S]) -> Option<usize> {
    let sub = args.first()?.as_ref();
    let after = |marks: &[&str]| {
        let at = args[1..].iter().position(|a| marks.contains(&a.as_ref()))? + 2;
        (at < args.len()).then_some(at)
    };
    match (cmd, sub) {
        ("uv" | "poetry" | "pdm" | "pipenv", "run") => runner_opts_end(&args[1..]).map(|i| i + 1),
        ("npx" | "bunx", _) => runner_opts_end(args),
        ("pnpm" | "yarn", "exec" | "dlx") => runner_opts_end(&args[1..]).map(|i| i + 1),
        ("nix", "develop" | "shell") => after(&["-c", "--command"]),
        ("mise", "exec" | "x") => after(&["--"]),
        ("direnv", "exec") => (args.len() > 2).then_some(2),
        _ => None,
    }
}

/// Whose stderr policy applies: `nix develop -c cargo build`, `timeout 300
/// cargo build` and `bash -c "cargo build"` are all a cargo build. Same
/// wrappers `classify_command` looks through, so parser and policy agree.
pub(crate) fn stderr_owner(name: &str, args: &[String]) -> (String, String) {
    let (owner, args) = inner_command(name, args);
    let sub = subcommand(&owner, &args);
    (owner, sub)
}

/// The program behind the wrappers, and its own arguments.
fn inner_command(name: &str, args: &[String]) -> (String, Vec<String>) {
    let name = crate::text_util::cmd_basename(name);
    let inner = match name {
        "timeout" | "gtimeout" => unwrap_timeout(args),
        "bash" | "sh" | "zsh" | "dash" => unwrap_shell_c(args),
        _ => unwrap_runner(name, args).map(<[String]>::to_vec),
    };
    match inner.as_deref().and_then(<[String]>::split_first) {
        Some((cmd, rest)) => inner_command(cmd, rest),
        None => (name.to_string(), args.to_vec()),
    }
}

/// Unwrap `timeout [OPTS] DURATION CMD [ARGS…]` to the inner command argv
/// so it reaches the right parser, like `bash -c`.
pub(crate) fn unwrap_timeout(args: &[String]) -> Option<Vec<String>> {
    timeout_inner_at(args).map(|i| args[i..].to_vec())
}

/// Where CMD starts in `timeout [OPTS] [--] DURATION CMD…`. The duration must
/// start with a digit, so `timeout --help` stays passthrough.
pub(crate) fn timeout_inner_at<S: AsRef<str>>(args: &[S]) -> Option<usize> {
    let mut i = 0;
    while let Some(a) = args.get(i).map(AsRef::as_ref) {
        if a == "--" {
            i += 1;
            break;
        }
        if !a.starts_with('-') {
            break;
        }
        i += if matches!(a, "-s" | "--signal" | "-k" | "--kill-after") {
            2
        } else {
            1
        };
    }
    let dur = args.get(i)?.as_ref();
    if !dur.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    (i + 1 < args.len()).then_some(i + 1)
}

/// Programs where `-h` is a real option (human-readable sizes, no filename).
const H_IS_AN_OPTION: &[&str] = &[
    "ls", "grep", "egrep", "fgrep", "du", "df", "free", "sort", "tree", "dir", "vdir", "eza",
    "exa", "rsync",
];

/// `cmd --help` / `cmd -h`: usage text, not a result. Parsing it misreads it
/// (`gh pr list -h` came back as a PR count, `cargo test -h` as "ok").
pub(crate) fn is_help_request<S: AsRef<str>>(cmd: &str, args: &[S]) -> bool {
    let program = crate::text_util::cmd_basename(cmd);
    let args: Vec<&str> = args
        .iter()
        .map(AsRef::as_ref)
        .take_while(|a| *a != "--")
        .collect();
    if args.contains(&"--help") {
        return true;
    }
    if !args.contains(&"-h") {
        return false;
    }
    // `git grep -h` drops the filename; every other `git <sub> -h` is usage.
    let git_grep = program == "git" && {
        let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        strip_git_global_opts(&owned).first().map(String::as_str) == Some("grep")
    };
    !(git_grep || H_IS_AN_OPTION.contains(&program))
}

/// Check if the command args contain flags that indicate structured output.
/// When the user explicitly requests JSON/structured output, we should passthrough.
pub(crate) fn has_structured_output_flag(args: &[String]) -> bool {
    args.iter().any(|a| {
        let s = a.as_str();
        s == "--json"
            || s == "--porcelain"
            || s == "--format=json"
            || s == "--output=json"
            || s == "-o=json"
            || s == "--format" && args.iter().any(|b| b == "json")
            || s.starts_with("--format=json")
            || s.starts_with("--output=json")
            || s.starts_with("--message-format=json")
            || s == "--message-format" && args.iter().any(|b| b.starts_with("json"))
    })
}

/// The command's subcommand: the first argument, except for git, whose global
/// options (`-C dir`, `-c k=v`, `--no-pager`) come before it.
pub(crate) fn subcommand(cmd: &str, args: &[String]) -> String {
    let first = if cmd == "git" {
        strip_git_global_opts(args).into_iter().next()
    } else {
        args.first().cloned()
    };
    first.unwrap_or_default()
}

/// What one of trs's own flags asks for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Flag {
    Format(crate::OutputFormat),
    Stats,
}

/// trs's own output flags, accepted after an external command
/// (`trs git status --json`).
const FLAGS: &[(&str, Flag)] = &[
    ("--json", Flag::Format(crate::OutputFormat::Json)),
    ("--csv", Flag::Format(crate::OutputFormat::Csv)),
    ("--tsv", Flag::Format(crate::OutputFormat::Tsv)),
    ("--agent", Flag::Format(crate::OutputFormat::Agent)),
    ("--compact", Flag::Format(crate::OutputFormat::Compact)),
    ("--raw", Flag::Format(crate::OutputFormat::Raw)),
    ("--stats", Flag::Stats),
];

pub(crate) fn trs_flag(arg: &str) -> Option<Flag> {
    FLAGS.iter().find(|(name, _)| *name == arg).map(|(_, f)| *f)
}

/// Whether the program itself defines `flag`, so trs must hand it over
/// instead of reading it as its own (`gh run list --json id`, `git log --raw`).
/// `args` are the command's arguments without trs's flags.
pub(crate) fn child_owns_format_flag(cmd: &str, args: &[String], flag: &str) -> bool {
    let name = crate::text_util::cmd_basename(cmd);
    // `timeout 5 python3 x.py --json`, `uv run python x.py --json`
    let (owner, args) = inner_command(name, args);
    match (owner.as_str(), flag) {
        // An interpreter's arguments are its script's, whatever they look like.
        ("python" | "python3", _) => true,
        (
            "gh" | "glab" | "npm" | "pnpm" | "yarn" | "bun" | "brew" | "cargo" | "rg" | "jest"
            | "vitest" | "webpack" | "curl" | "go" | "sqlite3" | "biome",
            "--json",
        ) => true,
        ("git", "--raw") => matches!(
            strip_git_global_opts(&args).first().map(String::as_str),
            Some(
                "diff" | "log" | "show" | "diff-tree" | "diff-index" | "diff-files" | "whatchanged"
            )
        ),
        ("kubectl" | "oc" | "curl" | "mysql" | "mariadb", "--raw") => true,
        ("rg" | "rsync" | "eslint" | "webpack", "--stats") => true,
        ("psql" | "sqlite3", "--csv") => true,
        _ => false,
    }
}

/// Splits `trs <cmd> ...` (argv without the program name) into the arguments
/// for the command and trs's own output flags.
///
/// A flag after the command is trs's only when trs has a formatter for that
/// command and the command does not take the flag itself. Everything else is
/// the command's: dropping it changes what the agent asked for (`gh run list
/// --json id` lost its `--json`, `git log --raw` its raw format). Before the
/// command (`trs --json git status`) a flag is always trs's. After a bare
/// `--` nothing is trs's.
pub(crate) fn split_format_flags(
    args: &[String],
) -> (Vec<String>, Option<crate::OutputFormat>, bool) {
    // Common case: no trs flag, nothing to classify or copy around.
    if !args.iter().any(|a| trs_flag(a).is_some()) {
        return (args.to_vec(), None, false);
    }
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let plain: Vec<String> = args[1..]
        .iter()
        .filter(|a| trs_flag(a).is_none())
        .cloned()
        .collect();
    let has_formatter = crate::classifier::classify_command(cmd, &plain).is_some();

    let mut kept = Vec::with_capacity(args.len());
    let (mut format, mut stats) = (None, false);
    for (i, arg) in args.iter().enumerate() {
        let ours = (1..end)
            .contains(&i)
            .then(|| trs_flag(arg))
            .flatten()
            .filter(|_| has_formatter && !child_owns_format_flag(cmd, &plain, arg));
        match ours {
            Some(Flag::Format(f)) => format = Some(f),
            Some(Flag::Stats) => stats = true,
            None => kept.push(arg.clone()),
        }
    }
    (kept, format, stats)
}

#[cfg(test)]
#[path = "classifier_args_tests.rs"]
mod tests;
