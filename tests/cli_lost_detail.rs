//! Output shapes that used to lose the one line that mattered.

use assert_cmd::Command;

fn parse(args: &[&str], input: &str) -> String {
    let out = Command::cargo_bin("trs")
        .unwrap()
        .arg("parse")
        .args(args)
        .write_stdin(input)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn colour_does_not_hide_errors() {
    let coloured = "\x1b[1m\x1b[91merror[E0308]\x1b[0m\x1b[1m: mismatched types\x1b[0m\n \
                    \x1b[1m\x1b[94m--> \x1b[0msrc/lib.rs:1:18\n";
    let out = parse(&["build"], coloured);
    assert!(out.contains("error[E0308]: mismatched types"), "{out}");
    let pretty = "\x1b[96msrc/a.ts\x1b[0m:\x1b[93m1\x1b[0m:\x1b[93m5\x1b[0m - \
                  \x1b[91merror\x1b[0m\x1b[90m TS2322: \x1b[0mType 'string'\n";
    let out = parse(&["lint"], pretty);
    assert!(
        out.contains("src/a.ts") && out.contains("TS2322 1:5"),
        "{out}"
    );
}

/// Escape codes inside an uncoloured diff are the file's own text.
#[test]
fn a_plain_diff_keeps_its_escape_codes() {
    let diff = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+\x1b[31mred\n";
    assert!(parse(&["git-diff"], diff).contains("\x1b[31mred"));
}

#[test]
fn a_new_executable_shows_its_mode() {
    let new = |mode: &str| {
        let head = "diff --git a/run.sh b/run.sh\nnew file mode ";
        format!("{head}{mode}\n--- /dev/null\n+++ b/run.sh\n@@ -0,0 +1 @@\n+ls\n")
    };
    assert!(parse(&["git-diff"], &new("100755")).contains("100755"));
    assert!(!parse(&["git-diff"], &new("100644")).contains("100644"));
}

#[test]
fn a_crash_line_is_not_folded_into_a_run_of_log_lines() {
    let steps: String = (1..40).map(|i| format!("step {i} done\n")).collect();
    for crash in [
        "Killed",
        "Segmentation fault (core dumped)",
        "open /data/x: permission denied",
        "reason: OOMKilled",
        "write: no space left on device",
    ] {
        let out = parse(&["logs"], &format!("{steps}{crash}\n{steps}"));
        assert!(out.contains(crash), "{crash}: {out}");
    }
    let out = parse(&["logs"], &format!("{steps}a skilled step\n{steps}"));
    assert!(!out.contains("[E]"), "{out}");
}

#[test]
fn cargo_test_says_why_a_test_without_a_panic_failed() {
    let input = "running 2 tests\ntest a - should panic ... FAILED\ntest b ... FAILED\n\n\
                 failures:\n\n---- a stdout ----\nnote: test did not panic as expected at src/lib.rs:3:28\n\
                 ---- b stdout ----\nconnecting\nError: \"io broke\"\n\n\
                 test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";
    let out = parse(&["cargo-test"], input);
    assert!(
        out.contains("a: test did not panic as expected at src/lib.rs:3:28"),
        "{out}"
    );
    assert!(out.contains("b: Error: \"io broke\""), "{out}");
}
