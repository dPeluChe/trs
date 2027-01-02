//! Helpers shared by the integration tests: `use crate::support;`.

#[cfg(unix)]
mod program;

#[cfg(unix)]
pub use program::write_program;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Vars that move an agent's config dir (src/agent_home.rs). A test with a
/// temp HOME clears them so trs never writes to the runner's real dirs.
pub const AGENT_HOME_VARS: &[&str] = &[
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "GEMINI_CLI_HOME",
    "COPILOT_HOME",
    "GROK_HOME",
    "FACTORY_HOME_OVERRIDE",
    "OPENCODE_CONFIG_DIR",
    "KILO_CONFIG_DIR",
    "XDG_CONFIG_HOME",
    "PI_CODING_AGENT_DIR",
    "KIRO_HOME",
];

pub fn clear_agent_homes(c: &mut assert_cmd::Command) -> &mut assert_cmd::Command {
    for v in AGENT_HOME_VARS {
        c.env_remove(v);
    }
    c
}

/// Fixed input for search, so results depend on no real source.
pub fn search_tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/search_tree")
}

/// `trs` running inside `search_tree`.
pub fn search_cmd() -> assert_cmd::Command {
    let mut cmd = assert_cmd::Command::cargo_bin("trs").unwrap();
    cmd.current_dir(search_tree());
    cmd
}

/// The one JSON document `--json` promises on stdout.
pub fn document(out: &std::process::Output) -> serde_json::Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not one JSON document ({e}): {stdout}"))
}

/// Run `git` in `dir` as a fixed identity, so commits work on a machine with
/// no git config (CI). Panics if git fails; returns its stdout.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `PATH` with `dir` first, so programs in it shadow the real ones.
pub fn path_with(dir: &Path) -> String {
    let path = std::env::var_os("PATH").unwrap();
    let dirs = std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&path));
    std::env::join_paths(dirs).unwrap().into_string().unwrap()
}

/// `run` with `path` unreadable, or None under root, which reads through the
/// mode bits and leaves no failure to see.
#[cfg(unix)]
pub fn while_locked<T>(path: &Path, run: impl FnOnce() -> T) -> Option<T> {
    use std::os::unix::fs::PermissionsExt;
    let set_mode = |mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o000);
    let enforced = std::fs::File::open(path).is_err();
    let out = run();
    set_mode(0o755);
    enforced.then_some(out)
}

/// A stand-in program: an executable `#!/bin/sh` script with this body.
#[cfg(unix)]
pub fn fake_program(path: &Path, body: &str) {
    write_program(path, &format!("#!/bin/sh\n{body}\n"));
}

/// A new copy of a program to run, made by another process as in `write_program`.
pub fn copy_program(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    if cfg!(windows) {
        std::fs::copy(from, to).unwrap();
        return;
    }
    let status = Command::new("cp").args([from, to]).status().unwrap();
    assert!(status.success(), "{}", to.display());
}

/// Write `text` to `root/rel`, creating parent dirs.
pub fn write_file(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Run `trs rewrite --caller <caller>` with `input` on stdin and `home` as
/// HOME and (under `trs/`) TRS_HOME. `None` means no output: the command was
/// left alone.
pub fn run_hook(
    caller: &str,
    input: &serde_json::Value,
    home: &Path,
    envs: &[(&str, &Path)],
    unset: &[&str],
    cwd: Option<&Path>,
) -> Option<serde_json::Value> {
    run_hook_with(&["--caller", caller], input, home, envs, unset, cwd)
}

/// `run_hook` with explicit `trs rewrite` flags (none = a legacy hook).
pub fn run_hook_with(
    flags: &[&str],
    input: &serde_json::Value,
    home: &Path,
    envs: &[(&str, &Path)],
    unset: &[&str],
    cwd: Option<&Path>,
) -> Option<serde_json::Value> {
    let mut c = assert_cmd::Command::cargo_bin("trs").unwrap();
    clear_agent_homes(&mut c);
    c.env("HOME", home)
        .env("USERPROFILE", home)
        .env_remove("CODEX_HOME")
        .env("TRS_HOME", home.join("trs"))
        .arg("rewrite")
        .args(flags)
        .write_stdin(input.to_string());
    for k in unset {
        c.env_remove(k);
    }
    for (k, v) in envs {
        c.env(k, v);
    }
    if let Some(cwd) = cwd {
        c.current_dir(cwd);
    }
    let out = c.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    (!text.trim().is_empty()).then(|| serde_json::from_str(&text).unwrap())
}

/// The `permissionDecision` of a Claude-shaped hook answer.
pub fn decision(v: &serde_json::Value) -> Option<&str> {
    v["hookSpecificOutput"]["permissionDecision"].as_str()
}

/// Every `.rs` file under `src/` as `(path from the repo root, text)`.
pub fn src_files() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    walk(&root.join("src"), &mut files);
    files
        .into_iter()
        .map(|f| {
            let rel = f.strip_prefix(root).unwrap().to_string_lossy();
            (rel.replace('\\', "/"), std::fs::read_to_string(&f).unwrap())
        })
        .collect()
}

/// `src_files` minus unit-test files, for guards on shipped code.
pub fn production_src_files() -> Vec<(String, String)> {
    src_files()
        .into_iter()
        .filter(|(rel, _)| {
            let is_test = rel.ends_with("/tests.rs") || rel.contains("_tests");
            !is_test && !rel.contains("/tests/")
        })
        .collect()
}
