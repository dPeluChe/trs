//! The verbatim gate: invocations whose output trs must leave byte-for-byte.

use super::*;

#[test]
fn a_caller_selected_field_list_is_left_alone() {
    // `gh api --jq '{name, url}'` returns valid JSON, so the gh-api pruner
    // would happily strip `url` back out: a key the caller named on purpose.
    // Caught as a live regression while sharing the verbatim predicate.
    assert!(is_verbatim_invocation(
        "gh",
        " api repos/o/r --jq '{name, url}'"
    ));
    assert!(is_verbatim_invocation("gh", " api repos/o/r -q .name"));
    assert!(is_verbatim_invocation(
        "gh",
        " api repos/o/r --template '{{.name}}'"
    ));
    // Without a selector the response is GitHub's full body: prune it.
    assert!(!is_verbatim_invocation("gh", " api repos/o/r"));
    // Keyed by subcommand, not just binary: `-t` is `--template` on `gh api`
    // but `--title` on these three, which would otherwise lose compression.
    assert!(!is_verbatim_invocation("gh", " pr create -t Title -b body"));
    assert!(!is_verbatim_invocation(
        "gh",
        " release create v1.0 -t Title"
    ));
    assert!(!is_verbatim_invocation("gh", " issue create -t Title"));
    // And it does not leak to other tools.
    assert!(!is_verbatim_invocation("npm", " test --jq x"));
}

#[test]
fn verbatim_gate_sees_through_a_shell_wrapper() {
    // `bash -c "column -t x"` must be left alone like a bare `column -t x`:
    // wrapping costs the child its tty, so `column` falls back to 80 columns
    // before anything downstream can help it.
    assert!(is_verbatim_invocation("column", " -t data.tsv"));
    assert!(is_verbatim_invocation("bash", " -c \"column -t data.tsv\""));
    assert!(is_verbatim_invocation("sh", " -c 'awk NR<=4 f.py'"));
    assert!(is_verbatim_invocation("bash", " -lc \"cut -c1-20 f.py\""));
    // Any part of a longer script, quoted (the hook) or not (the executor).
    let script = "cd x && awk '{print}' f.py";
    assert!(is_verbatim_invocation("bash", &format!(" -c \"{script}\"")));
    assert!(is_verbatim_invocation("bash", &format!("-c {script}")));
    assert!(is_verbatim_invocation("sh", "-c LC_ALL=C sort a; true"));
    assert!(is_verbatim_invocation(
        "bash",
        "-c git log | /usr/bin/cut -c1-9"
    ));
    assert!(is_verbatim_invocation("bash", " -c -e \"cut -c1-9 a\""));
    assert!(is_verbatim_invocation("bash", "-c -e -u cd x && sort a"));
    // Still compressible: the inner command is not verbatim.
    assert!(!is_verbatim_invocation("bash", "-c -e git status"));
    assert!(!is_verbatim_invocation("bash", "-c cd x && git status"));
    assert!(!is_verbatim_invocation("bash", "-c echo awk"));
    assert!(!is_verbatim_invocation("bash", "-c"));
    assert!(!is_verbatim_invocation("bash", " -c \"ls -la src\""));
    assert!(!is_verbatim_invocation("bash", " script.sh"));
    assert!(!is_verbatim_invocation("npm", " test"));
}

#[test]
fn compressible_commands_stay_out_of_the_verbatim_class() {
    // Regression guard: widening VERBATIM_COMMANDS to a command that has a
    // parser silently drops its compression instead of failing loudly.
    for name in ["ls", "git", "cargo", "npm", "grep", "find", "du", "poetry"] {
        assert!(!is_verbatim_command(name), "must stay compressible: {name}");
    }
}

#[test]
fn git_show_of_a_file_is_verbatim() {
    for rest in [
        "show HEAD:.github/workflows/ci.yml",
        "show origin/main:src/app.py",
        "-C ../other show main:README.md",
    ] {
        assert!(
            is_verbatim_invocation("git", rest),
            "must be verbatim: git {rest}"
        );
    }
    for rest in [
        "show HEAD",
        "show --stat HEAD~2",
        "log -5 --grep=fix:",
        "show",
    ] {
        assert!(
            !is_verbatim_invocation("git", rest),
            "must still compress: git {rest}"
        );
    }
}

#[test]
fn tail_is_verbatim_unless_it_reads_a_log() {
    for rest in [
        "-50 .github/workflows/ci.yml",
        "-n 20 src/main.rs",
        "README.md",
    ] {
        assert!(
            is_verbatim_invocation("tail", rest),
            "must be verbatim: tail {rest}"
        );
    }
    for rest in ["-100 app.log", "-f server.log", "-n 50"] {
        assert!(
            !is_verbatim_invocation("tail", rest),
            "log parser still applies: tail {rest}"
        );
    }
}

#[test]
fn git_log_with_a_chosen_layout_is_verbatim() {
    for rest in [
        "log -p -1",
        "log --stat -3",
        "log --format=%h%x09%s",
        "log --pretty=oneline",
        "log --graph",
    ] {
        assert!(
            is_verbatim_invocation("git", rest),
            "must be verbatim: git {rest}"
        );
    }
    for rest in ["log -5", "log --oneline -20", "log origin/main..HEAD"] {
        assert!(
            !is_verbatim_invocation("git", rest),
            "must still compress: git {rest}"
        );
    }
}

#[test]
fn git_diff_and_show_with_a_chosen_layout_are_verbatim() {
    for rest in [
        "diff --name-status",
        "diff HEAD~1 --numstat",
        "diff --shortstat",
        "diff --raw",
        "diff --summary",
        "diff --word-diff=color",
        "diff --color-words",
        "diff --patch",
        "show HEAD --name-only",
        "show --format=%H -s",
    ] {
        assert!(is_verbatim_invocation("git", rest), "{rest}");
    }
    for rest in ["diff", "diff HEAD~1", "diff --stat", "show HEAD"] {
        assert!(!is_verbatim_invocation("git", rest), "{rest}");
    }
}

#[test]
fn only_a_real_dash_c_marks_a_shell_command() {
    for flag in ["-c", "-lc", "-ec", "-xec"] {
        assert!(is_shell_command_flag(flag), "{flag}");
    }
    for flag in ["--norc", "--rc", "-", "c", "-1c", "-c=x"] {
        assert!(!is_shell_command_flag(flag), "{flag}");
    }
    assert!(is_verbatim_invocation(
        "bash",
        " -lc \"column -t data.tsv\""
    ));
    assert!(!is_verbatim_invocation(
        "bash",
        " --norc column -t data.tsv"
    ));
}
