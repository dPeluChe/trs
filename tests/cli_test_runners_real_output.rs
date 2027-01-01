//! Test-runner output captured from real runs, so the fixtures carry what the
//! tools actually print (padding, order, which stream) rather than what a
//! parser author expected.

use assert_cmd::Command;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("tests/fixture_data/{name}")).unwrap()
}

fn parse(args: &[&str], name: &str) -> String {
    parse_input(args, fixture(name))
}

fn parse_input(args: &[&str], input: String) -> String {
    let out = Command::cargo_bin("trs")
        .unwrap()
        .arg("parse")
        .args(args)
        .write_stdin(input)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn section<'a>(out: &'a str, from: &str, to: &str) -> &'a str {
    let start = out
        .find(from)
        .unwrap_or_else(|| panic!("no `{from}` in\n{out}"));
    let rest = &out[start..];
    &rest[..rest.find(to).unwrap_or(rest.len())]
}

/// bun prints each failure's details BEFORE its `(fail)` line. Reading them
/// as trailing details pinned the second failure's diff onto the first.
#[test]
fn bun_failures_carry_their_own_reason() {
    let out = parse(&["test", "--runner", "bun"], "bun_test_real_failures.txt");
    let first = section(&out, "formats currency", "rejects expired");
    assert!(
        first.contains(r#"Expected: "1,234.50""#) && first.contains(r#"Received: "1234.5""#),
        "{out}"
    );
    assert!(first.contains("math.test.ts:82:"), "location lost:\n{out}");
    assert!(
        !first.contains("\"expired\""),
        "second failure's diff leaked into the first:\n{out}"
    );
    let second = section(&out, "rejects expired", "\n\n");
    assert!(
        second.contains("\"expired\"") && second.contains("math.test.ts:83:"),
        "{out}"
    );
    assert!(
        !out.contains("82 | test("),
        "numbered source context should be dropped:\n{out}"
    );
}

/// assert_eq! prints the two values after the message; they are the fix.
#[test]
fn cargo_test_failures_keep_the_compared_values() {
    let out = parse(&["cargo-test"], "cargo_test_real_failures.txt");
    assert!(
        out.contains("addition drifted") && out.contains("(left: 4) (right: 5)"),
        "{out}"
    );
    assert!(out.contains("src/main.rs:67:45"), "{out}");
    assert!(out.contains("ParseIntError"), "{out}");
}

#[test]
fn the_json_of_cargo_test_lists_the_panics_in_one_order() {
    let run = || parse(&["cargo-test", "--json"], "cargo_test_real_failures.txt");
    let first = run();
    assert!(first.contains(r#""panics":{"tests::fails_on"#), "{first}");
    assert!((0..8).all(|_| run() == first), "{first}");
}

/// Each suite prints its own `finished in`; the summary used the last one, so
/// a 14 s run read as 0.01s.
#[test]
fn cargo_test_duration_is_the_sum_of_the_suites() {
    let input = "running 2 tests\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.50s\n\nrunning 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s\n";
    let out = Command::cargo_bin("trs")
        .unwrap()
        .args(["parse", "cargo-test"])
        .write_stdin(input)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&out.stdout);
    assert!(out.contains("1.75s"), "{out}");
}

#[test]
fn bun_counts_failing_files_and_a_lone_file() {
    for (fixture, total, passed, failed) in [
        ("bun_test_real_mixed_files.txt", 2, 1, 1),
        ("bun_test_real_one_file.txt", 1, 1, 0),
        ("bun_test_real_two_failing_files.txt", 3, 1, 2),
    ] {
        let out = parse(&["test", "-t", "bun", "--json"], fixture);
        let json: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(json["summary"]["suites_total"], total);
        assert_eq!(json["summary"]["suites_passed"], passed);
        assert_eq!(json["summary"]["suites_failed"], failed);
    }
}

#[test]
fn node_test_verdict_comes_from_the_footer_in_every_reporter() {
    for (runner, fixture, success, passed, failed, skipped) in [
        ("npm", "npm_test_real_node_failing.txt", false, 2, 1, 1),
        ("npm", "npm_test_real_node_tap.txt", false, 2, 1, 1),
        ("npm", "npm_test_real_node_passing.txt", true, 1, 0, 1),
        ("pnpm", "pnpm_test_real_node_failing.txt", false, 2, 1, 1),
    ] {
        let out = parse(&["test", "-t", runner, "--json"], fixture);
        let json: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(json["success"], success, "{fixture}");
        assert_eq!(json["is_empty"], false, "{fixture}");
        assert_eq!(json["summary"]["tests_passed"], passed, "{fixture}");
        assert_eq!(json["summary"]["tests_failed"], failed, "{fixture}");
        assert_eq!(json["summary"]["tests_skipped"], skipped, "{fixture}");
        if !success {
            let failed_tests = json["failed_tests"].to_string();
            assert!(failed_tests.contains("bad thing"), "{failed_tests}");
        }
    }
}

#[test]
fn node_test_failure_keeps_its_file_and_message_when_compacted() {
    let out = parse(&["test", "-t", "npm"], "npm_test_real_node_failing.txt");
    assert!(out.contains("FAIL: bad.test.js"), "{out}");
    assert!(out.contains("bad thing"), "{out}");
    assert!(out.contains("1 == 2"), "{out}");
    assert!(!out.contains("runInAsyncScope"), "{out}");
}

#[test]
fn node_test_counts_a_cancelled_test_as_a_failure() {
    let input = fixture("npm_test_real_node_passing.txt").replace("ℹ cancelled 0", "ℹ cancelled 1");
    let out = parse_input(&["test", "-t", "npm", "--json"], input);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["success"], false);
    assert_eq!(json["summary"]["tests_failed"], 1);
}

#[test]
fn output_with_no_tests_is_not_a_pass() {
    for runner in ["npm", "pnpm", "bun", "pytest", "jest", "vitest"] {
        let out = Command::cargo_bin("trs")
            .unwrap()
            .args(["--json", "parse", "test", "--runner", runner])
            .write_stdin("")
            .output()
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(json["is_empty"], true, "{runner}");
        assert_eq!(json["success"], false, "{runner}");
    }
}
