//! Parser tests for `go test` output, verbose and plain.

use super::*;

#[test]
fn test_go_test_verbose_all_pass() {
    let input = "\
=== RUN   TestAdd
--- PASS: TestAdd (0.00s)
=== RUN   TestSub
--- PASS: TestSub (0.00s)
PASS
ok  \tgithub.com/user/repo/math\t0.003s";

    let r = parse_go_test(input);
    assert!(r.success);
    assert_eq!(r.passed, 2);
    assert_eq!(r.failed, 0);
    assert_eq!(r.packages_ok, 1);
}

#[test]
fn test_go_test_verbose_with_failure() {
    let input = "\
=== RUN   TestAdd
--- PASS: TestAdd (0.00s)
=== RUN   TestBroken
math_test.go:15: expected 5, got 3
--- FAIL: TestBroken (0.00s)
FAIL
FAIL\tgithub.com/user/repo/math\t0.015s";

    let r = parse_go_test(input);
    assert!(!r.success);
    assert_eq!(r.passed, 1);
    assert_eq!(r.failed, 1);
    assert_eq!(r.failed_tests.len(), 1);
    assert_eq!(r.failed_tests[0].name, "TestBroken");
    assert!(r.failed_tests[0].message.contains("expected 5, got 3"));
}

#[test]
fn test_go_test_default_mode() {
    let input = "\
ok  \tgithub.com/user/repo/math\t0.003s
ok  \tgithub.com/user/repo/util\t0.001s
FAIL\tgithub.com/user/repo/api\t0.015s";

    let r = parse_go_test(input);
    assert!(!r.success);
    assert_eq!(r.packages_ok, 2);
    assert_eq!(r.packages_fail, 1);
    // Default mode: packages become the count unit
    assert_eq!(r.passed, 2);
    assert_eq!(r.failed, 1);
}

#[test]
fn test_go_test_with_skip() {
    let input = "\
=== RUN   TestFoo
--- PASS: TestFoo (0.00s)
=== RUN   TestBar
--- SKIP: TestBar (0.00s)
PASS
ok  \tgithub.com/user/repo/pkg\t0.002s";

    let r = parse_go_test(input);
    assert!(r.success);
    assert_eq!(r.passed, 1);
    assert_eq!(r.skipped, 1);
    assert_eq!(r.total, 2);
}

#[test]
fn test_go_test_compile_error() {
    let input = "\
# github.com/user/repo/broken
./broken.go:5:2: undefined: DoSomething
FAIL\tgithub.com/user/repo/broken [build failed]";

    let r = parse_go_test(input);
    assert!(!r.success);
    assert!(!r.compile_errors.is_empty());
    assert!(r.compile_errors[0].contains("github.com/user/repo/broken"));
}

#[test]
fn test_go_test_empty() {
    let r = parse_go_test("");
    assert!(r.success);
    assert_eq!(r.total, 0);
}

#[test]
fn test_go_test_compact_format() {
    let input = "\
=== RUN   TestOne
--- PASS: TestOne (0.00s)
=== RUN   TestTwo
--- FAIL: TestTwo (0.01s)
foo_test.go:10: mismatch
FAIL
FAIL\tgithub.com/user/repo\t0.015s";

    let r = parse_go_test(input);
    let output = format_go_test_compact(&r);
    assert!(output.contains("go test: FAILED"));
    assert!(output.contains("1 passed"));
    assert!(output.contains("1 failed"));
    assert!(output.contains("TestTwo"));
}

#[test]
fn test_go_test_json_format() {
    let input = "ok  \tgithub.com/user/repo\t0.003s";
    let r = parse_go_test(input);
    let json = format_go_test_json(&r);
    assert!(json.contains("\"success\":true"));
    assert!(json.contains("\"passed\":1"));
}

// Issue #320: plain `go test` prints the message after `--- FAIL`, not before.
#[test]
fn plain_mode_keeps_the_message_under_its_failure() {
    let input = "\
--- FAIL: TestA (0.00s)
    a_test.go:3: want 1 got 2
FAIL
FAIL\texample.com/x\t0.404s
FAIL";
    let r = parse_go_test(input);
    assert_eq!(r.failed_tests.len(), 1);
    assert_eq!(r.failed_tests[0].name, "TestA");
    assert_eq!(r.failed_tests[0].message, "a_test.go:3: want 1 got 2");
    assert_eq!(r.failed_tests[0].package, "example.com/x");
}

#[test]
fn a_subtest_message_goes_to_the_subtest_not_its_parent() {
    let plain = "\
--- FAIL: TestA (0.00s)
    a_test.go:3: want 1 got 2
--- FAIL: TestP (0.00s)
    --- FAIL: TestP/sub (0.00s)
        a_test.go:4: boom
FAIL
FAIL\texample.com/x\t0.006s";
    let verbose = "\
=== RUN   TestA
    a_test.go:3: want 1 got 2
--- FAIL: TestA (0.00s)
=== RUN   TestP
=== RUN   TestP/sub
    a_test.go:4: boom
--- FAIL: TestP (0.00s)
    --- FAIL: TestP/sub (0.00s)
FAIL
FAIL\texample.com/x\t0.006s";
    for input in [plain, verbose] {
        let r = parse_go_test(input);
        let msgs: Vec<(&str, &str)> = r
            .failed_tests
            .iter()
            .map(|f| (f.name.as_str(), f.message.as_str()))
            .collect();
        assert_eq!(
            msgs,
            [
                ("TestA", "a_test.go:3: want 1 got 2"),
                ("TestP", ""),
                ("TestP/sub", "a_test.go:4: boom"),
            ],
            "{input}"
        );
    }
}

#[test]
fn parallel_tests_keep_their_own_output() {
    let input = "\
=== RUN   TestPar
=== PAUSE TestPar
=== RUN   TestPar2
=== PAUSE TestPar2
=== CONT  TestPar2
    b_test.go:5: par2 fail
=== NAME  TestPar
    b_test.go:4: par fail
--- FAIL: TestPar (0.00s)
--- FAIL: TestPar2 (0.00s)
FAIL";
    let r = parse_go_test(input);
    assert_eq!(r.failed_tests[0].message, "b_test.go:4: par fail");
    assert_eq!(r.failed_tests[1].message, "b_test.go:5: par2 fail");
}

#[test]
fn a_panic_cause_stays_with_its_test() {
    let input = "\
--- FAIL: TestBoom (0.00s)
panic: assignment to entry in nil map [recovered]
\tpanic: assignment to entry in nil map

goroutine 6 [running]:
testing.tRunner.func1.2({0x1029d0540, 0x102ad5b70})
FAIL\texample.com/y\t0.009s";
    let r = parse_go_test(input);
    assert!(r.failed_tests[0]
        .message
        .starts_with("panic: assignment to entry in nil map [recovered]"));
    assert!(!r.failed_tests[0].message.contains("goroutine"));
}

#[test]
fn a_blank_line_or_a_subtest_does_not_split_a_message() {
    let input = "\
--- FAIL: TestMulti (0.00s)
    c_test.go:3: first part
\x20\x20\x20\x20\x20\x20\x20\x20
        second part
--- FAIL: TestParent (0.00s)
    c_test.go:4: parent own
    --- FAIL: TestParent/sub (0.00s)
        c_test.go:4: sub err
    c_test.go:4: parent after
FAIL";
    let r = parse_go_test(input);
    let msgs: Vec<&str> = r.failed_tests.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "c_test.go:3: first part\nsecond part",
            "c_test.go:4: parent own\nc_test.go:4: parent after",
            "c_test.go:4: sub err",
        ]
    );
}
