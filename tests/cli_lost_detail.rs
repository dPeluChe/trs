//! Output shapes that used to lose the one line that mattered.

#[cfg(unix)]
use crate::support;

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

#[cfg(unix)]
#[test]
fn a_build_failure_in_an_unknown_dialect_prints_its_text() {
    let bin = tempfile::tempdir().unwrap();
    support::fake_program(
        &bin.path().join("go"),
        "echo './b.go:3:2: declared and not used: x' >&2; exit 1",
    );
    let path = format!(
        "{}:{}",
        bin.path().display(),
        std::env::var("PATH").unwrap()
    );
    let out = Command::cargo_bin("trs")
        .unwrap()
        .args(["go", "build", "./..."])
        .env("PATH", path)
        .env("TRS_HOME", bin.path().join("home"))
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    assert!(out.contains("b.go:3:2: declared and not used: x"), "{out}");
}

#[test]
fn a_warning_about_a_name_that_says_generated_counts() {
    let out = parse(
        &["lint"],
        "warning: unused import: `generated::Foo`\n --> src/a.rs:3:5\n\n\
         warning: `x` (lib) generated 1 warning\n",
    );
    assert!(out.contains("lint: 1 ("), "{out}");
}

#[test]
fn a_lint_line_carries_the_message_next_to_the_rule() {
    let out = parse(
        &["lint"],
        "src/a.ts(1,7): error TS2322: Type 'string' is not assignable to type 'number'.\n",
    );
    assert!(
        out.contains("TS2322 1:7 Type 'string' is not assignable"),
        "{out}"
    );
}

#[test]
fn branches_that_also_live_on_the_remote_are_named() {
    let out = parse(
        &["git-branch"],
        "  feat\n* main\n  old\n  remotes/origin/feat\n  remotes/origin/main\n",
    );
    assert!(out.contains("also on origin: feat, main"), "{out}");
    let remote_only = parse(&["git-branch"], "  origin/feat\n  origin/main\n");
    assert!(!remote_only.contains("* "), "{remote_only}");
}

#[test]
fn frozen_requirements_are_dependencies() {
    let out = parse(&["deps"], "requests==2.32.3\nurllib3==2.2.1\n");
    assert!(
        out.contains("requests@2.32.3") && out.contains("dependencies: 2"),
        "{out}"
    );
}

#[test]
fn an_install_says_what_is_vulnerable() {
    let out = parse(
        &["install"],
        "\nadded 1 package in 1s\n\n1 high severity vulnerability\n",
    );
    assert!(out.contains("1 high severity vulnerability"), "{out}");
}

#[test]
fn a_benchmark_keeps_its_numbers() {
    let out = parse(
        &["go-test"],
        "goos: darwin\nBenchmarkParse-8   \t     100\t     11893 ns/op\nPASS\nok  \tx/y\t0.5s\n",
    );
    assert!(out.contains("BenchmarkParse-8 100 11893 ns/op"), "{out}");
}

#[test]
fn a_bare_level_after_the_time_is_a_level() {
    let line = "2026-12-30 10:00:00 INFO start\n2026-12-30 10:00:01 ERROR db down\n";
    let out = parse(&["logs"], &line.repeat(6));
    assert!(out.contains("error"), "{out}");
    assert!(!out.contains("other:12"), "{out}");
}

#[test]
fn what_a_passing_test_prints_is_not_a_compile_error() {
    let out = parse(
        &["cargo-test"],
        "running 1 test\nerror: only printed\ntest a ... ok\n\n\
         test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n",
    );
    assert!(
        !out.contains("only printed") && out.contains("1 passed"),
        "{out}"
    );
}
