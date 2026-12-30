//! Parser for `go test` output.
//!
//! Handles both verbose (`-v`) and default output:
//! - Verbose: `=== RUN`, `--- PASS/FAIL`, per-test details
//! - Default: package summaries, plus `--- FAIL` lines with their indented message
//! - Also handles `-json` (JSON lines) as a bonus

use super::super::common::{CommandContext, CommandResult, CommandStats};
use super::ParseHandler;
use crate::OutputFormat;
use std::collections::HashMap;

impl ParseHandler {
    /// Parse `go test` output into pass/fail/skip summary.
    pub(crate) fn handle_go_test(
        file: &Option<std::path::PathBuf>,
        ctx: &CommandContext,
    ) -> CommandResult {
        let input = Self::read_input(file)?;
        let input_bytes = input.len();

        let result = parse_go_test(&input);
        let found_nothing = result.total == 0
            && result.packages_ok == 0
            && result.packages_fail == 0
            && result.compile_errors.is_empty();
        if Self::unread(found_nothing, &input) {
            return Self::emit_unparsed(&input, "go-test", ctx);
        }

        let output = match ctx.format {
            OutputFormat::Json => format_go_test_json(&result),
            _ => format_go_test_compact(&result),
        };

        crate::parse_out::emit(&output);
        if ctx.stats {
            CommandStats::new()
                .with_reducer("go-test")
                .with_input_bytes(input_bytes)
                .with_output_bytes(output.len())
                .with_items_processed(result.total)
                .print();
        }
        Ok(())
    }
}

struct GoTestResult {
    passed: usize,
    failed: usize,
    skipped: usize,
    total: usize,
    packages_ok: usize,
    packages_fail: usize,
    failed_tests: Vec<GoFailedTest>,
    compile_errors: Vec<String>,
    benchmarks: Vec<String>,
    duration: Option<String>,
    success: bool,
}

struct GoFailedTest {
    name: String,
    package: String,
    message: String,
    indent: usize,
}

fn parse_go_test(input: &str) -> GoTestResult {
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut skipped = 0usize;
    let mut packages_ok = 0usize;
    let mut packages_fail = 0usize;
    let mut failed_tests: Vec<GoFailedTest> = Vec::new();
    let mut compile_errors: Vec<String> = Vec::new();
    let mut benchmarks: Vec<String> = Vec::new();
    let mut last_duration = None;

    // -v prints a test's output after its `=== RUN` and before its result line;
    // plain mode prints it after `--- FAIL:`, indented deeper than that line.
    let mut buffers: HashMap<String, String> = HashMap::new();
    let mut current = String::new();
    // Failures whose indented block is still open, innermost last.
    let mut open: Vec<usize> = Vec::new();
    // First failure of the package being read, and those with no `--- FAIL`.
    let mut package_start = 0usize;
    let mut crashes = 0usize;
    // The last named test already has its result: what follows is not its output.
    let mut current_done = false;

    for line in input.lines() {
        let t = line.trim();
        let indent = line.len() - line.trim_start().len();

        if let Some(rest) = t.strip_prefix("--- FAIL:") {
            failed += 1;
            let name = rest.split_whitespace().next().unwrap_or("unknown");
            let message = buffers
                .remove(name)
                .or_else(|| buffers.remove(""))
                .unwrap_or_default();
            failed_tests.push(GoFailedTest {
                name: name.to_string(),
                package: String::new(),
                message: message.trim().to_string(),
                indent,
            });
            open.retain(|&i| failed_tests[i].indent < indent);
            open.push(failed_tests.len() - 1);
            continue;
        }
        if let Some(rest) = t
            .strip_prefix("--- PASS:")
            .or_else(|| t.strip_prefix("--- SKIP:"))
        {
            if t.starts_with("--- PASS:") {
                passed += 1;
            } else {
                skipped += 1;
            }
            if let Some(name) = rest.split_whitespace().next() {
                buffers.remove(name);
                current_done |= name == current;
            }
            open.clear();
            continue;
        }

        if let Some(rest) = ["=== RUN", "=== PAUSE", "=== CONT", "=== NAME"]
            .iter()
            .find_map(|p| t.strip_prefix(p))
        {
            current = rest.trim().to_string();
            current_done = false;
            open.clear();
            continue;
        }

        // A blank line inside a message keeps its indent; a truly empty one
        // ends the block (it precedes a panic's goroutine dump). In -v, Go
        // >=1.20 prints `=== NAME` before another test's output.
        if !open.is_empty() && !line.is_empty() {
            // A panic's cause sits unindented right below its `--- FAIL`.
            if !t.starts_with("panic: ") {
                open.retain(|&i| failed_tests[i].indent < indent);
            }
            if let Some(&i) = open.last() {
                let msg = &mut failed_tests[i].message;
                if !t.is_empty() {
                    if !msg.is_empty() {
                        msg.push('\n');
                    }
                    msg.push_str(t);
                }
                continue;
            }
        }
        open.clear();

        // "BenchmarkParse-8   \t  100  \t 11893 ns/op"
        if t.starts_with("Benchmark") && t.contains(" ns/op") {
            benchmarks.push(t.split_whitespace().collect::<Vec<_>>().join(" "));
            continue;
        }

        // Package summary: "ok  \tgithub.com/user/repo/pkg\t0.123s"
        if t.starts_with("ok") && t.contains('\t') {
            packages_ok += 1;
            buffers.clear();
            current.clear();
            package_start = failed_tests.len();
            if let Some(dur) = t.rsplit('\t').next() {
                let dur = dur.trim();
                if dur.ends_with('s') {
                    last_duration = Some(dur.to_string());
                }
            }
            continue;
        }

        // Package failure: "FAIL\tgithub.com/user/repo/pkg\t0.015s"
        if t.starts_with("FAIL") && t.contains('\t') {
            packages_fail += 1;
            let parts: Vec<&str> = t.split('\t').collect();
            if parts.len() >= 2 {
                let pkg = parts[1].trim().to_string();
                // Associate package with recent failed tests that have no package
                for ft in failed_tests.iter_mut().rev() {
                    if ft.package.is_empty() {
                        ft.package = pkg.clone();
                    } else {
                        break;
                    }
                }
            }
            // A panic, `log.Fatal` or a timeout ends the package with no
            // `--- FAIL`: its text is the only cause there is.
            let output = buffers
                .remove(&current)
                .or_else(|| buffers.remove(""))
                .unwrap_or_default();
            if failed_tests.len() == package_start && compile_errors.is_empty() {
                let message = super::go_crash::cause(&output);
                if !message.is_empty() {
                    crashes += 1;
                    let package = parts.get(1).map_or("", |p| p.trim()).to_string();
                    let in_test = !current.is_empty() && !current_done;
                    failed_tests.push(GoFailedTest {
                        name: if in_test {
                            current.clone()
                        } else {
                            package.clone()
                        },
                        package,
                        message,
                        indent: 0,
                    });
                }
            }
            buffers.clear();
            current.clear();
            package_start = failed_tests.len();
            if let Some(dur) = parts.last() {
                let dur = dur.trim();
                if dur.ends_with('s') {
                    last_duration = Some(dur.to_string());
                }
            }
            continue;
        }

        // "?   \tpkg\t[no test files]"
        if t.starts_with('?') && t.contains('\t') {
            continue;
        }

        // Bare "FAIL" line (no tab) — package-level failure marker
        if t == "FAIL" {
            continue;
        }

        // "PASS" alone — default mode all-pass indicator
        if t == "PASS" {
            continue;
        }

        // Compile error
        if t.starts_with("# ") && t.contains('/') {
            // "# github.com/user/repo/pkg" — compile error header
            compile_errors.push(t.to_string());
            continue;
        }
        if !compile_errors.is_empty()
            && (t.contains(": undefined:")
                || t.contains(": cannot ")
                || t.contains(": not enough")
                || t.contains(": too many")
                || t.contains(".go:"))
        {
            compile_errors.push(format!("  {}", t));
            continue;
        }

        if !t.is_empty() {
            let buf = buffers.entry(current.clone()).or_default();
            if !buf.is_empty() {
                buf.push('\n');
            }
            buf.push_str(t);
        }
    }

    // Default mode: if we have package counts but no individual test counts,
    // report packages as the unit
    if passed == 0 && failed == 0 && skipped == 0 && (packages_ok > 0 || packages_fail > 0) {
        passed = packages_ok;
        failed = packages_fail;
    } else {
        failed += crashes;
    }

    let total = passed + failed + skipped;
    let success = failed == 0 && compile_errors.is_empty();

    GoTestResult {
        passed,
        failed,
        skipped,
        total,
        packages_ok,
        packages_fail,
        failed_tests,
        compile_errors,
        benchmarks,
        duration: last_duration,
        success,
    }
}

fn format_go_test_compact(r: &GoTestResult) -> String {
    let mut out = String::new();

    if !r.compile_errors.is_empty() {
        out.push_str(&format!("compile errors ({}):\n", r.compile_errors.len()));
        for err in r.compile_errors.iter().take(10) {
            out.push_str(&format!("  {}\n", err));
        }
        if r.compile_errors.len() > 10 {
            crate::parse_out::mark_dropped();
            out.push_str(&format!("  ...+{} more\n", r.compile_errors.len() - 10));
        }
    }

    let status = if r.success { "ok" } else { "FAILED" };
    out.push_str(&format!("go test: {} ({} passed", status, r.passed));
    if r.failed > 0 {
        out.push_str(&format!(", {} failed", r.failed));
    }
    if r.skipped > 0 {
        out.push_str(&format!(", {} skipped", r.skipped));
    }
    if r.packages_ok + r.packages_fail > 1 {
        out.push_str(&format!(", {} pkgs", r.packages_ok + r.packages_fail));
    }
    if let Some(ref dur) = r.duration {
        out.push_str(&format!(", {}", dur));
    }
    out.push_str(")\n");
    for bench in &r.benchmarks {
        out.push_str(&format!("  {bench}\n"));
    }

    if !r.failed_tests.is_empty() {
        out.push_str(&format!("failures ({}):\n", r.failed_tests.len()));
        for ft in &r.failed_tests {
            if ft.package.is_empty() || ft.package == ft.name {
                out.push_str(&format!("  {}\n", ft.name));
            } else {
                out.push_str(&format!("  {} ({})\n", ft.name, ft.package));
            }
            if !ft.message.is_empty() {
                // Show first 3 lines of error
                for (i, line) in ft.message.lines().enumerate() {
                    if i >= 3 {
                        let remaining = ft.message.lines().count() - 3;
                        if remaining > 0 {
                            out.push_str(&format!("      ...+{} lines\n", remaining));
                        }
                        break;
                    }
                    out.push_str(&format!("      {}\n", line));
                }
            }
        }
    }

    out
}

fn format_go_test_json(r: &GoTestResult) -> String {
    let failed_tests: Vec<serde_json::Value> = r
        .failed_tests
        .iter()
        .map(|ft| {
            serde_json::json!({
                "name": ft.name,
                "package": ft.package,
                "message": ft.message,
            })
        })
        .collect();

    serde_json::json!({
        "success": r.success,
        "passed": r.passed,
        "failed": r.failed,
        "skipped": r.skipped,
        "total": r.total,
        "packages_ok": r.packages_ok,
        "packages_fail": r.packages_fail,
        "duration": r.duration,
        "failed_tests": failed_tests,
        "compile_errors": r.compile_errors,
        "benchmarks": r.benchmarks,
    })
    .to_string()
}

#[cfg(test)]
#[path = "go_test_tests.rs"]
mod tests;
