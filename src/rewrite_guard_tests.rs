use super::{accepted, never_wrap, rewrite_is_sound, skips_git_hooks as skips};
use crate::rewrite_decide::{decide, maybe_rewrite};

#[test]
fn destructive_commands_are_never_wrapped_whatever_their_prefix() {
    for cmd in [
        "rm -rf build",
        "/bin/rm -rf build",
        "FOO=1 rm -rf build",
        "time rm -rf build",
        "command rm -rf build",
        "nohup rm -rf build",
        "sudo rm -rf build",
        "mv a b",
        "cp -R a b",
        "chmod -R 700 x",
        "kill -9 123",
        "dd if=a of=b",
        "find . -name '*.tmp' -delete",
        "find . -exec rm {} +",
        "mkfs.ext4 /dev/x",
        "S=/tmp/x && rm -rf $S/*",
        "cd /tmp && rm -rf x",
        "env rm -rf build",
        "nix develop -c rm -rf build",
        "xargs rm < list",
        "git clean -fdx",
        "git reset --hard HEAD~1",
        "rsync -a --delete a/ b/",
        "git -C repo clean -fdx",
        "git reset -q --hard",
    ] {
        assert_eq!(maybe_rewrite(cmd), None, "{cmd}");
    }
    // Windows `timeout` only waits; elsewhere it runs the command after it.
    if !cfg!(windows) {
        assert_eq!(maybe_rewrite("timeout 5 rm -rf build"), None);
        assert!(!accepted("timeout 5 rm -rf x", "trs timeout 5 rm -rf x"));
    }
}

/// `trs X` runs X as a child: a builtin that sets shell state would set it in
/// trs's process and leave the shell's `$S` empty, as in the incident.
#[test]
fn shell_builtins_that_set_state_are_never_wrapped() {
    for cmd in [
        "read S < f && rm -rf $S/x",
        "declare S=/p && ls $S",
        "typeset S=/p && ls $S",
        "readonly S=/p && ls $S",
        "local S=/p && ls $S",
        "eval S=/p && ls $S",
        ": ${S:=/p} && ls $S",
        "let n=1",
        "printf -v S /p && ls $S",
        "umask 077",
        "pushd /tmp",
        "! cargo test",
        "[[ -f x ]]",
        "trap 'x' EXIT",
        "export S=/p && rm -rf $S/*",
        "cd build && make install",
        "set -e && cargo test",
        "unset S && ls",
        "source x.sh && ls",
        ". x.sh && ls",
        "alias ll=ls && ls",
        "unalias ll && ls",
        "exec 2>/dev/null && ls",
        "exec 3>&1 && ls",
        "exec && ls",
    ] {
        // The builtin's segment must come back exactly as written.
        let first = cmd.split(" && ").next().unwrap();
        let out = maybe_rewrite(cmd).unwrap_or_else(|| cmd.to_string());
        assert!(
            out.starts_with(&format!("{first} && ")) || out == first,
            "{cmd} -> {out}"
        );
    }
}

/// `trs diff a b` runs trs's own `diff` (which executes `a`), not diff(1):
/// a program named like a trs subcommand must run as written.
#[test]
fn programs_named_like_a_trs_subcommand_are_never_wrapped() {
    for cmd in [
        "diff a b",
        "diff -u a b",
        "tail -n 5 log",
        "help cd",
        "git status && diff a b",
    ] {
        let out = maybe_rewrite(cmd).unwrap_or_default();
        assert!(
            !out.contains("trs diff") && !out.contains("trs tail"),
            "{cmd} -> {out}"
        );
        assert!(!out.contains("trs help"), "{cmd} -> {out}");
    }
    assert!(!accepted("diff a b", "trs diff a b"));
    assert!(!accepted("ls -l", "trs -l"));
}

/// Under trs the output is a pipe: an editor or pager breaks, a REPL waits
/// for input the agent cannot see.
#[test]
fn interactive_programs_are_never_wrapped() {
    for cmd in [
        "vim f",
        "less log",
        "top",
        "watch ls",
        "python3",
        "psql",
        "FOO=1 nano f",
    ] {
        assert_eq!(maybe_rewrite(cmd), None, "{cmd}");
    }
    for cmd in ["python3 script.py", "psql -c 'select 1'", "node build.js"] {
        assert!(!never_wrap(cmd), "{cmd}");
    }
}

#[test]
fn read_only_relatives_of_destructive_commands_are_still_wrapped() {
    for cmd in [
        "find . -name x",
        "find . -name '*.rs' -exec grep -l foo {} +",
        "git reset HEAD file",
        "rsync -an a/ b/",
        "printf '%s' x",
        "cargo test",
    ] {
        assert!(!never_wrap(cmd), "{cmd}");
    }
}

#[test]
fn the_rest_of_a_chain_around_a_destructive_command_is_still_wrapped() {
    assert_eq!(
        maybe_rewrite("cd /tmp && rm -rf x && git status").as_deref(),
        Some("cd /tmp && rm -rf x && trs git status")
    );
}

#[test]
fn an_unsound_rewrite_is_rejected() {
    let bad = [
        // The 2026-11-29 rewrite: S became trs's env, $S expanded empty.
        ("S=/p && du -sh $S", "S=/p trs && du -sh $S"),
        ("rm -rf x", "trs rm -rf x"),
        ("git status", "trs git status --short"),
        ("git status", "trs"),
        ("ls a", "trs ls > a"),
        ("ls", "trs ls b"),
        // Spacing inside quotes is content.
        ("git commit -m \"a  b\"", "trs git commit -m \"a b\""),
        // An agent tag is only valid at the head of a segment.
        ("ls a", "trs ls TRS_AGENT=claude a"),
        // trs mid-command turns a word into the program.
        ("git status", "git trs status"),
        ("cargo test -- x", "cargo test -- trs x"),
        // trs would run the assignment as its program.
        ("FOO=1 cargo t", "trs FOO=1 cargo t"),
        // Mentioning pipefail is no pass: only the exact wrap is exempt.
        ("cargo t # pipefail", "cargo trs t # pipefail"),
        // decide skips these by prefix; the guard must refuse them on its own.
        ("export S=/p && ls $S", "trs export S=/p && trs ls $S"),
        ("cd build && make", "trs cd build && trs make"),
        ("unalias ll && ls", "trs unalias ll && trs ls"),
        ("exec 2>/dev/null && ls", "exec trs 2>/dev/null && trs ls"),
    ];
    for (orig, rewritten) in bad {
        assert!(!accepted(orig, rewritten), "{orig} -> {rewritten}");
    }
    assert!(rewrite_is_sound("S=1 && ls $S", "S=1 && trs ls $S"));
    assert!(rewrite_is_sound("FOO=1 cargo t", "FOO=1 trs cargo t"));
    assert!(rewrite_is_sound("time cargo t", "time trs cargo t"));
    assert!(rewrite_is_sound("uv run pytest", "uv run trs pytest"));
    assert!(rewrite_is_sound(
        "cd x && git status",
        "cd x && TRS_AGENT=claude trs git status"
    ));
}

/// Every chain shape around every kind of command: the unchecked decision
/// itself must only ever insert `trs` before a wrappable command.
#[test]
fn every_generated_chain_rewrites_soundly() {
    let heads = [
        "",
        "S=/tmp/x && ",
        "S=/tmp/x B=2 && ",
        "export S=/tmp/x && ",
        "cd /tmp && ",
        "S=/tmp/x && cd $S && ",
        "FOO=1 ",
        "time ",
        "command ",
        "read S < f && ",
        "declare S=/tmp/x && ",
        "cargo test || ",
        "git status && git commit -m \"a && trs b\" && ",
    ];
    let bodies = [
        "ls $S",
        "du -sh $S",
        "git status",
        "cargo test",
        "rm -rf $S/*",
        "rm -rf \"${S:?}\"/x",
        "mv $S/a $S/b",
        "find $S -delete",
        "sudo ls",
        "ls \"$S\" # note",
        ": ${S:=/tmp/x}",
        "! cargo test",
        "git commit -m \"x && trs y\"",
        "grep -r \"a && b\" .",
    ];
    let tails = ["", " && ls $S", " && rm -rf $S/x", " && S=2"];
    let mut rewritten = 0;
    for h in heads {
        for b in bodies {
            for t in tails {
                let cmd = format!("{h}{b}{t}");
                if let Some(r) = decide(&cmd) {
                    rewritten += 1;
                    assert!(rewrite_is_sound(&cmd, &r), "{cmd} -> {r}");
                    // What the agent really runs: the rewrite plus agent tags.
                    let tagged = crate::rewrite::tag_with_agent_for(&r, "claude", false);
                    assert!(accepted(&cmd, &tagged), "{cmd} -> {tagged}");
                }
            }
        }
    }
    assert!(
        rewritten > 100,
        "only {rewritten} rewrites: the matrix lost coverage"
    );
}

/// Runs each command, its rewrite and the agent-tagged rewrite under `sh`
/// (and zsh when present) with a `trs` that only executes its arguments:
/// output, exit status and files left must match.
#[cfg(unix)]
#[test]
fn a_rewritten_command_does_exactly_what_the_original_does() {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    let root = tempfile::tempdir().unwrap();
    let shim = root.path().join("bin");
    std::fs::create_dir(&shim).unwrap();
    let trs = shim.join("trs");
    std::fs::write(&trs, "#!/bin/sh\nexec \"$@\"\n").unwrap();
    std::fs::set_permissions(&trs, std::fs::Permissions::from_mode(0o755)).unwrap();
    let work = root.path().join("work");

    let reset = |dir: &Path| {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a"), "alpha\n").unwrap();
        std::fs::write(dir.join("sub/c"), "gamma\n").unwrap();
    };
    let tree = |dir: &Path| -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                out.push(e.path().strip_prefix(dir).unwrap().display().to_string());
                if e.path().is_dir() {
                    stack.push(e.path());
                }
            }
        }
        out.sort();
        out
    };
    let path = format!("{}:{}", shim.display(), std::env::var("PATH").unwrap());
    let run = |shell: &str, cmd: &str| {
        reset(&work);
        // -u: an unset variable aborts instead of expanding to nothing.
        let mut command = match shell {
            "zsh" => {
                // -f: no user startup files, so the result does not depend on them.
                let mut z = Command::new("zsh");
                z.arg("-f");
                z
            }
            _ => Command::new("sh"),
        };
        let out = command
            .args(["-u", "-c", cmd])
            .env("PATH", &path)
            .env("T", &work)
            .env_remove("TRS_BIN")
            .output()
            .unwrap();
        (out.stdout, out.stderr, out.status.code(), tree(&work))
    };

    let cases = [
        "S=$T && ls $S && du -sk $S/a",
        "S=$T && rm -rf \"${S:?}/sub\" && ls $S",
        "export S=$T && ls $S",
        "A=$T B=a && ls $A/$B",
        "X=$T && Y=$X/sub && ls $Y",
        "cd $T && ls && wc -c a",
        "S=$T && cd $S && ls sub",
        "LC_ALL=C ls $T",
        "command ls $T",
        "ls $T # trailing note",
        "S=$T && mv $S/a $S/moved && ls $S",
        "S=$T && ls $S/missing",
        "read S < $T/a && ls $T && printf '%s\\n' $S",
        ": ${S:=$T} && ls $S",
        "eval S=$T && ls $S",
        "S=$T && git -C $S status --porcelain 2>&1 && ls $S",
        "S=$T && printf '%s\\n' \"a && trs b\" && ls $S",
        "exec 2>/dev/null && ls $T",
        "S=$T && diff $S/a $S/sub/c && ls $S",
    ];
    // zsh is what Claude Code runs here; CI images may only have sh.
    let has_zsh = Command::new("zsh").arg("-c").arg("true").output().is_ok();
    let shells: &[&str] = if has_zsh { &["sh", "zsh"] } else { &["sh"] };
    let mut rewritten = 0;
    for cmd in cases {
        let Some(r) = maybe_rewrite(cmd) else {
            continue;
        };
        rewritten += 1;
        let tagged = crate::rewrite::tag_with_agent_for(&r, "claude", false);
        for &sh in shells {
            let expected = run(sh, cmd);
            assert_eq!(expected, run(sh, &r), "{sh}: {cmd} -> {r}");
            assert_eq!(expected, run(sh, &tagged), "{sh}: {cmd} -> {tagged}");
        }
    }
    assert!(rewritten >= 10, "only {rewritten} cases were rewritten");
}

#[test]
fn only_a_real_option_skips_the_git_hooks() {
    for c in [
        "git commit --no-verify -m x",
        "git commit -n -m x",
        "git commit -an -m x",
        "git commit -m x -n",
        "git commit -m x --no-verify",
        "git push --no-verify",
        "git push origin main --no-verify",
        "git commit -m x & git push --no-verify",
        "git commit -m x && git commit -n",
    ] {
        assert!(skips(c), "{c}");
    }
    for c in [
        r#"git commit -m "sort -n order""#,
        "git commit -m 'use -n here'",
        r#"git commit -m "--no-verify is banned""#,
        "git commit -m -n",
        "git commit -m x -- -n",
        "git commit -m x && sort -n f",
        "git commit -mfoo-n",
        "git commit -uno -m x",
        "git commit -Snkey -m x",
        "git push -n",
        "git push --dry-run -n origin",
        r#"git push -o "a -n b""#,
    ] {
        assert!(!skips(c), "{c}");
    }
}
