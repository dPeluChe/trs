//! What a command is for: reading, searching, building... `trs stats
//! --by-category` groups the history with it, so it is computed when shown and
//! covers entries recorded before the categories existed.

use crate::classifier_args::{runner_inner_at, timeout_inner_at};
use crate::rewrite_decide::looks_like_env_assignment;
use crate::text_util::cmd_basename;

pub(crate) const OTHER: &str = "other";

/// Each program is in one row. `build` holds tests, linters and package managers.
#[rustfmt::skip]
const CATEGORIES: &[(&str, &[&str])] = &[
    ("read", &[
        "awk", "base64", "basenc", "bat", "cat", "cmp", "column", "comm", "cut", "diff", "expand",
        "file", "fold", "head", "hexdump", "iconv", "join", "jq", "less", "more", "nl", "od",
        "paste", "pdftotext", "read", "rev", "sed", "sort", "stat", "strings", "tac", "tail", "tr",
        "unexpand", "uniq", "wc", "xxd", "yq",
    ]),
    ("search", &[
        "ack", "ag", "egrep", "exa", "eza", "fd", "fgrep", "find", "grep", "locate", "ls", "lsd",
        "mdfind", "rg", "search", "tree", "which",
    ]),
    ("git", &["gh", "git", "gitleaks", "glab", "lefthook"]),
    ("build", &[
        "biome", "black", "bun", "bunx", "cargo", "clang", "cmake", "esbuild", "eslint", "flake8",
        "g++", "gcc", "go", "gofmt", "golangci-lint", "gradle", "gradlew", "gradlew.bat", "javac",
        "jest", "make", "mvn", "mvnw", "mvnw.cmd", "mypy", "ninja", "npm", "npx", "pip", "pip3",
        "playwright", "pnpm", "poetry", "prettier", "pylint", "pytest", "ruff", "rustc", "rustfmt",
        "rustup", "shellcheck", "swift", "swiftc", "tsc", "turbo", "uv", "uvx", "vite", "vitest",
        "webpack", "xcodebuild", "xcodegen", "yarn",
    ]),
    ("script", &[
        "bash", "dash", "deno", "node", "osascript", "perl", "php", "python", "python3", "ruby",
        "sh", "tsx", "zsh",
    ]),
    ("write", &[
        "chmod", "chown", "cp", "install", "ln", "mkdir", "mktemp", "mv", "patch", "replace", "rm",
        "rmdir", "rsync", "tar", "tee", "touch", "unzip", "zip",
    ]),
    ("network", &[
        "aws", "az", "curl", "dig", "gcloud", "heroku", "http", "nc", "ping", "scp", "ssh",
        "vercel", "wget", "whois", "wrangler",
    ]),
    ("system", &[
        "brew", "date", "df", "docker", "docker-compose", "du", "env", "htop", "journalctl",
        "kill", "kubectl", "launchctl", "lsof", "mariadb", "mysql", "pgrep", "pkill", "podman",
        "printenv", "ps", "psql", "pwd", "redis-cli", "security", "sleep", "sqlite3", "sysctl",
        "systemctl", "top", "uname", "xcrun",
    ]),
];

/// Shell words that set up a script, so the command after them names it.
const SETUP: &[&str] = &[
    ":", "[", "cd", "echo", "exit", "export", "printf", "pwd", "set", "source", "test", "true",
    "wait",
];

const SHELLS: &[&str] = &["bash", "dash", "sh", "zsh"];

/// The names in display order, `other` last.
pub(crate) fn all() -> impl Iterator<Item = &'static str> {
    CATEGORIES.iter().map(|(name, _)| *name).chain([OTHER])
}

/// The category of a logged command line; `other` when nothing matches.
pub(crate) fn of(cmd: &str) -> &'static str {
    let words: Vec<&str> = cmd.split_whitespace().collect();
    of_words(&words, cmd)
}

/// `line` is the text the words came from: a `-c` script is lexed from it.
fn of_words(words: &[&str], line: &str) -> &'static str {
    let assignments = words
        .iter()
        .take_while(|w| looks_like_env_assignment(w))
        .count();
    let Some((prog, args)) = words[assignments..].split_first() else {
        return OTHER;
    };
    let prog = cmd_basename(prog);
    if let Some(at) = inner_at(prog, args) {
        let inner = of_words(&args[at..], line);
        if inner != OTHER {
            return inner;
        }
    }
    if SHELLS.contains(&prog) {
        if let Some(category) = script_category(line) {
            return category;
        }
    }
    if edits_in_place(prog, args) {
        return "write";
    }
    CATEGORIES
        .iter()
        .find(|(_, programs)| programs.contains(&prog))
        .map_or(OTHER, |(name, _)| name)
}

pub(crate) fn edits_in_place(prog: &str, args: &[&str]) -> bool {
    // After a letter of `valued` the rest of the word is its value: `-es/i/o/`.
    let (edits, valued) = match prog {
        "sed" => ("iI", "ef"),
        "perl" => ("i", "eEFImMxDCV"),
        _ => return false,
    };
    args.iter().any(|arg| {
        let Some(letters) = arg.strip_prefix('-') else {
            return false;
        };
        if let Some(long) = letters.strip_prefix('-') {
            return long.starts_with("in-place");
        }
        let flag = letters
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .find(|c| edits.contains(*c) || valued.contains(*c));
        flag.is_some_and(|c| edits.contains(c))
    })
}

/// Where the command starts that `prog` runs for the caller: `timeout 60 cargo
/// test` and `poetry run pytest` are builds.
fn inner_at(prog: &str, args: &[&str]) -> Option<usize> {
    let first = args.first()?;
    match prog {
        "timeout" | "gtimeout" => timeout_inner_at(args),
        "python" | "python3" if *first == "-m" => Some(1),
        "rtk" if *first == "proxy" => Some(1),
        "command" | "env" | "exec" | "nice" | "nohup" | "rtk" | "sudo" | "time" | "trs"
            if !first.starts_with('-') =>
        {
            Some(0)
        }
        _ => runner_inner_at(prog, args),
    }
}

/// The first command of a `-c` script that does more than set it up.
fn script_category(line: &str) -> Option<&'static str> {
    let script = crate::command_verbatim::shell_script(line)?;
    crate::shell_lex::commands(script).iter().find_map(|words| {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let name = cmd_basename(words.iter().find(|w| !looks_like_env_assignment(w))?);
        // One level: a shell inside the script is a script.
        if SETUP.contains(&name) || SHELLS.contains(&name) {
            return None;
        }
        Some(of_words(&words, "")).filter(|c| *c != OTHER)
    })
}

#[cfg(test)]
#[path = "command_category_tests.rs"]
mod tests;
