use super::skips_git_hooks as skips;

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

#[test]
fn the_check_reads_every_command_in_the_text() {
    for c in [
        "git status\ngit commit -n -m x",
        "git status; git commit -n",
        "git status;git commit -n",
        "git commit -n -m x | tail -3",
        "git push --no-verify 2>&1 | tail -3",
        "git -C dir commit -n",
        "git -c a.b=c --git-dir=x push --no-verify",
        "git commit -m \"$(date)\" -n",
        "git commit -m \"$(cat <<'EOF'\nit's done\nEOF\n)\" --no-verify",
        "out=$(git commit -n -m x)",
        "FOO=1 git commit -n",
        "time git commit -n",
        "timeout 60 git push --no-verify",
        "if git commit -n; then echo; fi",
        "(cd x && git commit -n)",
        "bash -c 'git commit -n'",
        "bash -lc \"cd x && git commit -n\"",
        "/usr/bin/git commit -n",
        "trs git commit -n",
        "env A=1 git commit \"--no-verify\"",
    ] {
        assert!(skips(c), "{c}");
    }
    for c in [
        "cat > f <<EOF\ngit commit -n\nEOF",
        "git commit -F - <<'EOF'\nfix\n\ngit commit -n && git push --no-verify\nEOF",
        "git commit -m \"$(cat <<'EOF'\ngit commit -n; it's a doc\nEOF\n)\"",
        "git commit -m x # -n",
        "echo git commit -n",
        "grep -rn 'git commit -n' docs",
        "git log -n 3",
        "git -C commit log -n 3",
        "TRS_SKIP=1 git commit -n",
        "git status && TRS_SKIP=1 git push --no-verify",
        "git commit -m x\nsort -n f",
    ] {
        assert!(!skips(c), "{c}");
    }
}

#[test]
fn options_of_the_lead_do_not_hide_the_commit() {
    for cmd in [
        "sudo -u root git commit -n",
        "env -u GIT_DIR git commit --no-verify -m x",
        "bash -ce 'git commit -n'",
        "bash -c -e 'git commit -n'",
        "git --config-env user.email=X commit -n",
    ] {
        assert!(super::skips_git_hooks(cmd), "{cmd}");
    }
    for cmd in ["sudo -u root git commit -m x", "bash -ce 'git commit -m x'"] {
        assert!(!super::skips_git_hooks(cmd), "{cmd}");
    }
}
