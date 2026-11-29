//! A shell variable set at the head of a chain must stay a shell variable:
//! reading it as an env prefix once turned `rm -rf $S/*` into `rm -rf /*`.

use super::{maybe_rewrite, split_env_prefix};

#[test]
fn an_assignment_heading_a_chain_stays_a_shell_variable() {
    assert_eq!(
        maybe_rewrite("S=/tmp/xx && du -sh $S && rm -rf $S/* && du -sh $S").as_deref(),
        Some("S=/tmp/xx && trs du -sh $S && trs rm -rf $S/* && trs du -sh $S")
    );
    assert_eq!(
        maybe_rewrite("S=/tmp/xx && ls $S").as_deref(),
        Some("S=/tmp/xx && trs ls $S")
    );
    assert_eq!(
        maybe_rewrite("A=1 B=2 && git status").as_deref(),
        Some("A=1 B=2 && trs git status")
    );
}

#[test]
fn an_env_prefix_still_binds_to_the_first_command_of_a_chain() {
    assert_eq!(
        maybe_rewrite("RUSTFLAGS=-C cargo build && git status").as_deref(),
        Some("RUSTFLAGS=-C trs cargo build && trs git status")
    );
}

#[test]
fn assignments_followed_by_an_operator_are_not_a_prefix() {
    for cmd in [
        "S=x && ls",
        "S=x || ls",
        "S=x | cat",
        "S=x ; ls",
        "S=x > f",
        "S=x",
    ] {
        assert!(split_env_prefix(cmd).is_none(), "{cmd}");
    }
    assert!(split_env_prefix("S=x ls").is_some());
}

#[test]
fn no_rewrite_leaves_trs_as_the_whole_command_of_an_assignment() {
    let cmds = [
        "S=/tmp/xx && rm -rf $S/*",
        "cd /tmp && S=x && du -sh $S",
        "X=1 && Y=2 && cargo test",
        "S=x && git log -5 && rm -rf $S/tmp",
    ];
    for cmd in cmds {
        let out = maybe_rewrite(cmd).unwrap_or_default();
        for seg in out.split(" && ") {
            let words: Vec<&str> = seg.split_whitespace().collect();
            let bare_trs = words.last() == Some(&"trs")
                && words[..words.len() - 1]
                    .iter()
                    .all(|w| super::looks_like_env_assignment(w));
            assert!(!bare_trs, "{cmd} -> {out}");
        }
    }
}
