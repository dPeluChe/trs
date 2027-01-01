//! What Claude Code checks besides its `Bash(...)` rules: the files a command
//! names and the folder it runs in. It does not know which arguments of
//! `trs wc` are files, so these checks run here, on the original command.
//! Observed cases: docs/development/agent-integrations.md.

use crate::rewrite_permissions::glob;
use crate::shell_lex::commands;
use std::path::{Component, Path, PathBuf};

/// Programs whose paths Claude Code checks itself, seen by running each one
/// without trs on a file outside the project. An extra one only costs a prompt.
#[rustfmt::skip]
const CHECKED: [&str; 45] = [
    "awk", "b2sum", "base64", "cat", "cmp", "column", "comm", "cp", "cut", "diff", "file", "find",
    "git", "grep", "head", "hexdump", "jq", "less", "ln", "ls", "md5sum", "mkdir", "more", "mv",
    "nl", "od", "paste", "rg", "rm", "rmdir", "sed", "sha1sum", "sha256sum", "sha512sum", "shuf",
    "sort", "stat", "strings", "tac", "tail", "tee", "touch", "tr", "uniq", "wc",
];

/// Where the command is allowed to be: the session's folder and the extra ones
/// of `permissions.additionalDirectories`.
pub(crate) struct Place<'a> {
    pub(crate) cwd: &'a Path,
    pub(crate) extra: &'a [PathBuf],
}

impl Place<'_> {
    /// No part reads or moves out of the allowed folders, and git never runs
    /// after a `cd` into another one: Claude asks for those even with an
    /// `allow` rule.
    pub(crate) fn holds(&self, cmd: &str) -> bool {
        let mut dir = resolve(self.cwd, "");
        let mut moved = false;
        for words in commands(cmd) {
            let words = without_env(&words);
            let Some(prog) = words.first() else { continue };
            match prog.as_str() {
                "cd" => {
                    let target = words.get(1).map_or("~", String::as_str);
                    if target == "-" || !self.reaches(&dir, target) {
                        return false;
                    }
                    let to = resolve(&dir, target);
                    moved |= to != dir;
                    dir = to;
                }
                "pushd" | "popd" => return false,
                _ if moved && words.iter().any(|w| program(w) == "git") => return false,
                p if CHECKED.contains(&program(p)) => {
                    if matches!(program(p), "sed" | "awk") && !plain_script(words) {
                        return false;
                    }
                    let mut files = file_args(words);
                    if !files.all(|f| self.reaches(self.cwd, f) && self.reaches(&dir, f)) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    fn reaches(&self, dir: &Path, word: &str) -> bool {
        if word.starts_with('~') || word.contains(['$', '`']) || braces(word) {
            return false;
        }
        let path = resolve(dir, word);
        let root = resolve(self.cwd, "");
        path.starts_with(root) || self.extra.iter().any(|d| path.starts_with(resolve(d, "")))
    }
}

/// `{a,b}` and `{1..3}` name several files; `HEAD@{1}` does not.
fn braces(word: &str) -> bool {
    word.split_once('{')
        .is_some_and(|(_, rest)| rest.contains(',') || rest.contains(".."))
}

fn program(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    name.strip_suffix(".exe").unwrap_or(name)
}

/// The script of a `sed` or `awk` reads, writes and runs nothing by itself.
/// Unknown forms count as not plain.
fn plain_script(words: &[String]) -> bool {
    static SED: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let sed = SED.get_or_init(|| {
        let address = r"(\d+|\$|/[^/]*/)";
        let one = format!(
            r"({address}(,[+~]?{address})?!?)?\s*([pdq=]|s/[^/]*/[^/]*/[gpiI0-9]*|s\|[^|]*\|[^|]*\|[gpiI0-9]*|s#[^#]*#[^#]*#[gpiI0-9]*)?"
        );
        regex::Regex::new(&format!(r"^\s*{one}(\s*;\s*{one})*\s*$")).expect("valid pattern")
    });
    if program(&words[0]) == "awk" {
        // `-F :` puts a word before the script, so every word is looked at.
        let acts = ["system", "getline", "ARGV", ">", "|", "@"];
        return !words[1..].iter().any(|w| {
            // Any other option can load code: `-f`, `-i`, `-l`, `-E`, `--file`.
            let option = w.starts_with('-') && !w.starts_with("-F") && !w.starts_with("-v");
            option || acts.iter().any(|a| w.contains(a))
        });
    }
    let mut plain = words[1..].iter().skip_while(|w| {
        w.strip_prefix('-')
            .is_some_and(|o| !o.is_empty() && o.chars().all(|c| "nErsuz".contains(c)))
    });
    plain.next().is_some_and(|script| sed.is_match(script)) && !plain.any(|w| w.starts_with('-'))
}

/// A `sed` or `awk` script trs cannot vouch for. With another part of the chain
/// wrapped, Claude Code always asks; as written, it decides by itself.
pub(crate) fn has_unread_script(cmd: &str) -> bool {
    commands(cmd).iter().any(|words| {
        let words = without_env(words);
        words
            .first()
            .is_some_and(|p| matches!(program(p), "sed" | "awk"))
            && !plain_script(words)
    })
}

/// The arguments that can be files. The first plain word of a search, `sed` or
/// `awk` is its pattern or script unless `-e`/`-f` gives one.
pub(crate) fn file_args(words: &[String]) -> impl Iterator<Item = &str> {
    let search = matches!(program(&words[0]), "grep" | "rg" | "sed" | "awk" | "jq");
    let explicit = words
        .iter()
        .any(|w| w.starts_with("-e") || w.starts_with("-f"));
    let git = program(&words[0]) == "git";
    words[1..]
        .iter()
        .filter_map(move |w| match w.strip_prefix('-') {
            None => Some(w.as_str()),
            // `--out=x`, `-t/etc`.
            Some(opt) if !git => match opt.split_once('=') {
                Some((_, value)) => Some(value),
                None => opt.find('/').map(|i| &opt[i..]),
            },
            Some(_) => None,
        })
        .skip(usize::from(search && !explicit))
}

pub(crate) fn without_env(words: &[String]) -> &[String] {
    let skip = words
        .iter()
        .take_while(|w| crate::rewrite_decide::looks_like_env_assignment(w))
        .count();
    &words[skip..]
}

/// `word` seen from `dir`, without `.` and `..`; the disk is not looked at.
pub(crate) fn normalized(dir: &Path, word: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for part in dir.join(word).components() {
        match part {
            Component::ParentDir => {
                path.pop();
            }
            Component::CurDir => {}
            other => path.push(other),
        }
    }
    path
}

/// `word` seen from `dir`, with `..` and links followed as far as it exists.
fn resolve(dir: &Path, word: &str) -> PathBuf {
    let path = normalized(dir, word);
    // The part that exists decides: `/tmp/new/a` is `/private/tmp/new/a`.
    for known in path.ancestors() {
        if let Ok(real) = known.canonicalize() {
            let rest = path.strip_prefix(known).unwrap_or(Path::new(""));
            return real.join(rest);
        }
    }
    path
}

/// A word of `cmd` names a file that a `Read(...)` or `Edit(...)` rule covers.
/// Errs towards yes: the only cost is that the command runs uncompressed.
pub(crate) fn names_ruled_file<'a>(
    cmd: &str,
    cwd: &Path,
    rules: impl Iterator<Item = &'a String>,
) -> bool {
    let patterns: Vec<String> = rules.filter_map(|r| pattern(r)).collect();
    if patterns.is_empty() {
        return false;
    }
    let mut dir = cwd.to_path_buf();
    for words in commands(cmd) {
        let words = without_env(&words);
        if words.first().is_some_and(|w| w == "cd") {
            dir = resolve(&dir, words.get(1).map_or("", String::as_str));
        }
        for word in words.iter().skip(1) {
            // The shell decides which files these are, so a rule may cover one.
            if word.contains(['*', '?', '[']) || braces(word) {
                return true;
            }
            // `--file=x`, `HEAD:x`.
            let tails = word.match_indices(['=', ':']).map(|(i, _)| &word[i + 1..]);
            for name in std::iter::once(word.as_str()).chain(tails) {
                let name = name.strip_prefix("~/").unwrap_or(name);
                let seen = [cwd.join(name), resolve(cwd, name), resolve(&dir, name)];
                let covered = |p: &PathBuf| {
                    let p = comparable(&p.to_string_lossy());
                    patterns.iter().any(|pat| covers(pat, &p))
                };
                if seen.iter().any(covered) {
                    return true;
                }
            }
        }
    }
    false
}

fn comparable(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

fn covers(pattern: &str, path: &str) -> bool {
    glob(format!("*/{pattern}").as_bytes(), path.as_bytes())
        || glob(format!("*/{pattern}/*").as_bytes(), path.as_bytes())
}

/// The part of a file rule that identifies the file, wherever the rule is
/// anchored (`//abs`, `~/home`, `/settings`, `./cwd`).
fn pattern(rule: &str) -> Option<String> {
    let (tool, rest) = rule.split_once('(').unwrap_or((rule, ")"));
    if !matches!(tool, "Read" | "Edit" | "Write") {
        return None;
    }
    let mut p = comparable(rest.strip_suffix(')')?);
    if p.starts_with('!') {
        return None;
    }
    while let Some(rest) = ["~/", "./", "**/", "/"]
        .iter()
        .find_map(|a| p.strip_prefix(a))
    {
        p = rest.to_string();
    }
    while let Some(rest) = ["/**", "/*", "/"].iter().find_map(|z| p.strip_suffix(z)) {
        p = rest.to_string();
    }
    let mut out = String::new();
    let mut chars = p
        .replace("/**/", "/*")
        .replace('?', "*")
        .chars()
        .collect::<Vec<_>>()
        .into_iter();
    while let Some(c) = chars.next() {
        if c == '[' {
            chars.find(|c| *c == ']');
            out.push('*');
        } else {
            out.push(c);
        }
    }
    Some(if out.is_empty() { "*".into() } else { out })
}

#[cfg(test)]
#[path = "rewrite_paths_tests.rs"]
mod tests;
